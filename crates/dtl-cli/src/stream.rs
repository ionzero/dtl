//! Where input comes from and output goes to.

use crate::failure::{written, Failure};
use std::cell::RefCell;
use std::fs::File;
use std::io::{self, BufWriter, Read, Write};
use std::rc::Rc;

type Target = BufWriter<Box<dyn Write>>;

/// Standard output, or a file that is created when there is something to write.
/// So an error before then leaves the file alone.
#[derive(Clone)]
pub struct Shared {
    file: Option<String>,
    writer: Rc<RefCell<Option<Target>>>,
}

impl Shared {
    pub fn new(file: Option<String>) -> Self {
        let file = file.filter(|file| file != "stdout");
        Shared { file, writer: Rc::default() }
    }
}

impl Write for Shared {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut writer = self.writer.borrow_mut();
        if writer.is_none() {
            let target: Box<dyn Write> = match &self.file {
                Some(file) => Box::new(File::create(file)?),
                None => Box::new(io::stdout()),
            };
            *writer = Some(BufWriter::new(target));
        }
        writer.as_mut().expect("it was just opened").write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.writer.borrow_mut().as_mut().map_or(Ok(()), |writer| writer.flush())
    }
}

/// Input that sends out what has been written before it waits for more, so that
/// `tail -f file | dtl` shows each line as it comes.
pub struct Watched {
    pub reader: Box<dyn Read>,
    pub output: Shared,
}

impl Read for Watched {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        // An error here is about the output, and must not look like bad input.
        if let Err(Failure(code, message)) = written(self.output.flush()) {
            eprintln!("dtl: {message}");
            std::process::exit(code.into());
        }
        self.reader.read(buffer)
    }
}
