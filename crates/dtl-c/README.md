# libdtl

`libdtl` lets C and C++ programs use DTL, the Data Transformation Language.
[The main page](https://github.com/ionzero/dtl) shows you the language.

`example.c` is a full program. `dtl.h` has the documentation of all the functions.

## Install the library

1. Download the `dtl` archive for your platform from the
   [Releases page](https://github.com/ionzero/dtl/releases).
2. Extract the archive to a folder, for example `/opt/dtl`. You can move this folder later.
3. If the folder is not a standard location, tell your build tool where it is:

```sh
export PKG_CONFIG_PATH=/opt/dtl/lib/pkgconfig      # for pkg-config
cmake -DCMAKE_PREFIX_PATH=/opt/dtl ...             # for CMake
```

To build the library from the source, you must have Rust, a C compiler and Python. Install
`cargo-c` with `cargo install cargo-c`, and then run `./install.sh /usr/local`.

## Build your program

With `pkg-config`:

```sh
cc example.c $(pkg-config --cflags --libs dtl) -o example
```

With CMake:

```cmake
find_package(dtl 7 REQUIRED)
target_link_libraries(app dtl::dtl)       # or dtl::static
```

To use the static library without CMake, give the name of the file. `-ldtl` selects the shared
library:

```sh
cc app.c -I/opt/dtl/include /opt/dtl/lib/libdtl.a -lpthread -ldl -lm
```

## Versions

`DTL_VERSION` is the version of the header. `dtl_version()` gives the version of the library.

If the first number of the version is the same, a newer library operates with your program. You
do not have to build your program again. The name of the shared library has this number in it,
for example `libdtl.so.7`. Thus you can install version 7 and version 8 on the same computer.

## License

LGPL 2.1 or later. This is a summary, and not legal advice:

- All programs can use the shared library.
- If the static library is in your program, users must be able to link your program with a
  different version of `libdtl`.
- `THIRD-PARTY.txt` has the licenses of the software in the library. Give this file to the users
  of your program.
- One small part, num-modular, has only the Apache 2.0 license. You cannot use this license
  together with the GPL version 2 only.
