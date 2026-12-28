//! What can go wrong in a command.

use std::io;

/// What went wrong, and the exit code for it.
pub struct Failure(pub u8, pub String);

/// The transform or the command line is wrong.
pub fn usage(message: impl ToString) -> Failure {
    Failure(1, message.to_string())
}

/// The input is wrong.
pub fn unreadable(message: impl ToString) -> Failure {
    Failure(2, message.to_string())
}

/// A reader that has seen enough, such as `head`, is not a problem.
pub fn written(result: io::Result<()>) -> Result<(), Failure> {
    match result {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => std::process::exit(0),
        Err(error) => Err(unreadable(format!("cannot write: {error}"))),
        Ok(()) => Ok(()),
    }
}
