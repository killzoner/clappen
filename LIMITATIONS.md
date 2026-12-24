# Limitations

The examples use a mod exported as `server`, with the struct `ServerOptions` and its field `url`. `server!("test")` makes the prefixed copy `TestServerOptions`, with the field `test_url`.

## `#[clappen]`

- Providing custom `long` or `env` to your fields is not supported.

  ```rust
  struct ServerOptions {
      #[arg(long = "address")] // every copy gets the same `--address`
      url: String,
  }
  ```

- Probably some edge cases are not covered. For example, `clap` `subcommand`s should be working, but it was not tested extensively as my use case is mainly reusing `struct`s in a mono repository fashion.

- If you invoke the generated macro twice in one module (`server!()` and `server!("test")`), a `use` item in the mod gives the error E0252. Write full paths. A `use` item outside the mod works only if no other struct flattens this one.

  ```rust
  // fails
  use std::fmt;
  impl fmt::Display for ServerOptions { /* .. */ }

  // works
  impl std::fmt::Display for ServerOptions { /* .. */ }
  ```

- If you flatten a struct from another module of the same crate, `apply = $crate::nested` gives the error "macro-expanded `macro_export` macros from the current crate cannot be referred to by absolute paths". Export the macro again next to its mod, and use that path.

  ```rust
  // in the module `options`, after the mod that has `export = nested`
  pub use nested;

  // in the parent
  #[clappen_command(apply = $crate::options::nested, prefix = "test")]
  ```

- If you invoke two macros in one module, and both structs flatten a struct in a field with the same name, the error is E0428. Invoke each macro in its own module.

  ```rust
  // fails: `ServerOptions` and `ClientOptions` both have a flattened field `nested`
  server!();
  client!();

  // works
  mod server_options { server!(); }
  mod client_options { client!(); }
  ```

- If you invoke a macro that another crate exports, your crate must also have `clappen` in its `Cargo.toml`. If not, the error is E0433.

- If another crate invokes your macro, `crate::Level` in the struct means a type of that crate, and the error is E0425. `$crate::Level` is a syntax error there. Give your crate its own name, and use that name in the path. The other crate must have your crate in its `Cargo.toml` under the same name.

  ```rust
  // in `lib.rs` of the crate `my_crate`
  extern crate self as my_crate;

  // in the mod
  struct ServerOptions {
      level: ::my_crate::Level,
  }
  ```

- A `macro_rules!` in the mod gives a compile error when it uses a repetition (`$(..)*`) or a metavariable that the generated macro also uses (`$prefix`, `$field`, `$command_prefix`, `$parent_default`). Define the macro outside the mod, before it.

  ```rust
  // works: the macro before the mod
  macro_rules! sum {
      ($($x:expr),*) => { 0 $(+ $x)* };
  }

  #[clappen::clappen(export = server)]
  mod server {
      struct ServerOptions {
          url: String,
      }

      impl ServerOptions {
          fn total(&self) -> u32 {
              // fails: the same `macro_rules! sum` here
              sum!(1, 2)
          }
      }
  }
  ```

## `impl` blocks in the mod

- References to fields with more than 1 nesting level won't work - like `self.my_field_level1.my_field_level2`.\
  \
  Generally this should not be needed because you want to get something *out* of your reusable struct parser (and Rust might get in your way for borrow-related things).\
  \
  If you *still* want to do that, you can write custom getter functions, and the renamed fields will be picked in the `impl` blocks.

  ```rust
  // fails: `nested` is a flattened child
  fn nested_url(&self) -> String { self.nested.url.clone() }

  // works: with `pub fn url(&self) -> String` in the child's own impl
  fn nested_url(&self) -> String { self.nested.url() }
  ```

- clappen renames a field only where the code reads `self.url`. In a prefixed copy, `Self { url }` gives the error E0560, and `other.url` with `other: &Self` gives E0609. Use a `#[clappen_template_impl]` with `Prefixed` in its header.

## `#[clappen_template_impl]`

In the copy for `"test"`, this template reads `value.test_url`:

```rust
#[clappen_template_impl]
impl From<Prefixed> for Base {
    fn from(value: Prefixed) -> Self {
        Self { url: value.url }
    }
}
```

A macro cannot see types. Thus clappen renames a prefixed field only when it reads the field on one of these values:

- `self`, and `Self { .. }` in an impl for a tag.
- A method param, a `let` or a closure param with a tag type: `value: Prefixed`, `value: &Prefixed`, `other: &Self`, `value: Box<Prefixed>` (also `Rc` and `Arc`).
- An element of a typed tuple or array pattern: `(value, n): (Prefixed, u8)`.

The root struct (`Base`) must be in scope where you invoke the macro. This is also necessary for each flattened struct that has a template: invoke `nested!()` in the same module, or import its root (`use crate::options::MyStruct;`). If not, the error is E0425.

If you invoke the macro in the crate that defines it, `apply = $crate::nested` gives an error. Use the `pub use` workaround in the `#[clappen]` section.

The code in the table that follows gives a compile error in the prefixed copies.

| Code | Error | Workaround |
|---|---|---|
| A field read on another expression: `values[0].url`, `get().url`, `(*value).url` | E0609 | Give the value a name with a type: `let one: &Prefixed = &values[0];`, then `one.url`. Write `value.url` in place of `(*value).url` |
| A `fn` or an `impl` in a method body: `fn url_of(v: &Prefixed) -> String { v.url.clone() }` | E0609 or E0560 | Move it out of the method body, for example into the template impl |
| A value with no tag type: `let copy = value.clone();`, `\|x\| x.url`, `for v in &values`, `if let Some(v) = opt`, `Option<Prefixed>` | E0609 | Give the value a tag type: `\|x: &Prefixed\| x.url`, `let v: &Prefixed = v;` |
| A tag-typed name used again for a value of another type in the same method: `let value = Fallback::default();`, `Some(value) =>` | E0609 | Use another name |
| A field or a tag in a macro body that is not a list of expressions or statements: `info!(url = %self.url)`, `json!({"url": self.url})`, `matches!(v, Some(x) if x == self.url)`, `my_macro!(key => Self { url })` | E0609, E0560, E0422, E0425 or E0433 | Make or read the value before the macro: `let url = &self.url;`, then `info!(url = %url)` |
| A field or a tag in the args of an attribute: `#[instrument(fields(url = %self.url))]`, `#[my_attr(Prefixed)]` | E0609 or E0425, in the code that the attribute makes | Read the field in the method body |
| A local alias of a tag: `type P = Prefixed;`, `use Prefixed as P;` | E0609 or E0432 | Write the tag |
| A field read through a flattened child: `self.nested.url` | E0609 or E0615 | Add a `pub` getter in a regular impl of the child (`self.nested.url()`), or convert the child first (`MyStruct::from(value.nested).url`) |
| A flattened struct converted in one step: `nested: value.nested.into()` | E0277 | Convert through its root: `nested: MyStruct::from(value.nested).into()`. `MyStruct` must also have the template `impl From<Base> for Prefixed` |
| An impl with no `Prefixed` in its header: `impl Base { .. }`, `impl Display for Base` | E0592 or E0119, with two or more copies | Put `Prefixed` in the header (`impl From<Prefixed> for Base`). If the impl does not use `Prefixed`, write a regular impl |
| A template method that one copy does not use, with `-D warnings` | `dead_code` | Add `#[allow(dead_code)]` to the template impl |
| A template on a flattened struct that has private fields | E0616 or E0451 | Make the fields `pub(crate)`, or `pub` if another crate invokes the macro |
| A `use` item in the mod of a flattened struct, when its template uses the imported name | E0433 | Write full paths |
| `..` in a tuple pattern: `(first, .., last): (Prefixed, u8, u8, Prefixed)` | E0609 | Write each element: `(first, _, _, last)` |
| A typed closure in a `const` of the impl, when a later method uses the same param name for another type | E0609 | Use another name |

**A wrong field read can compile.** The errors in the table assume that the field does not exist. If a struct has both a field `url` and a field `test_url`, the copy for `"test"` can read the wrong one with no error. To prevent this, give each `Prefixed` value a type, and do not use its name again for another type in the same method.
