# libdtl

DTL, the Data Transformation Language, as a C library.

```sh
cc example.c $(pkg-config --cflags --libs dtl) -o example
```

`example.c` is a whole program, and `dtl.h` describes every function.

## Installing

Unpack the archive for your platform anywhere, such as `/usr/local`. Its files find
each other from where they are. `pkg-config` and CMake find them if they are in a
usual place, and otherwise need to be told:

```sh
export PKG_CONFIG_PATH=/opt/dtl/lib/pkgconfig
cmake -DCMAKE_PREFIX_PATH=/opt/dtl ...
```

With CMake:

```cmake
find_package(dtl 7 REQUIRED)
target_link_libraries(app dtl::dtl)       # or dtl::static
```

To link the static library without CMake, name the file, because `-ldtl` prefers the
shared one: `cc app.c -I... .../lib/libdtl.a -lpthread -ldl -lm`.

To build it instead, with Rust, a C compiler and Python: `cargo install cargo-c`, and
then `./install.sh /usr/local`.

## Versions

`DTL_VERSION` is the version of the header, and `dtl_version()` that of the library. A
program that was built with one version works with every later version that has the
same first number, without being built again. The name of the shared library has that
number, as in `libdtl.so.7`, so versions that do not go together can be installed together.

## License

LGPL 2.1 or later. In short, and not as legal advice: any program can use the shared
library. A program with the static library inside must also be available in a form that
can be linked again with a changed libdtl. `THIRD-PARTY.txt` has the licenses of the
software inside the library, which go along with it. One small part, num-modular, is
under Apache 2.0 only, which does not go with programs that are GPL version 2 only.

## Making a release

Change the version in `Cargo.toml` and `include/dtl.h`; a test checks that they agree.
Then `./package.sh folder` makes and tests the archive for the machine it runs on.
`hide.sh` keeps PCRE2 and the Rust library out of sight in the static library.
