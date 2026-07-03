# PHP/Rust MySQL Query Builder

Rust MySQL Query Builder is an experimental Rust port of the PHP query builder in
[`rkr/php-mysql-query-builder`](https://packagist.org/packages/rkr/php-mysql-query-builder). It uses [`ext-php-rs`](https://crates.io/crates/ext-php-rs) to
expose native PHP classes while keeping the existing PHP-facing database API
usable through a thin adapter.

The current implementation is intentionally hybrid:

- Rust owns the state and SQL rendering for `SELECT`, `INSERT`, `UPDATE`, and
  `DELETE` builders.
- PHP keeps the existing PDO execution path, transactions, logging, quoting via
  `PDO::quote()`, fetch helpers, and callback handling.
- `Kir\MySQL\Databases\RustMySQL` is an opt-in adapter. The original PHP
  implementation remains available under `php/`.

## Project Layout

```text
.
├── Cargo.toml                 Rust extension crate
├── src/lib.rs                 Native ext-php-rs builder classes
├── php/                       Original PHP package
├── php/src/Rust/              PHP adapter classes around native builders
├── php/src/Databases/RustMySQL.php
└── php/tests/Rust/            Native-adapter parity smoke tests
```

The native extension registers these PHP classes:

- `Kir\MySQL\Rust\NativeSelect`
- `Kir\MySQL\Rust\NativeInsert`
- `Kir\MySQL\Rust\NativeUpdate`
- `Kir\MySQL\Rust\NativeDelete`

Application code should normally use `Kir\MySQL\Databases\RustMySQL`, not those
native classes directly.

## Requirements

- A recent stable Rust toolchain with Rust 2024 edition support.
- PHP 8.0+ CLI and development files for the same PHP runtime.
- `php-config` available in `PATH`.
- PHP extensions required by the PHP package: `pdo`, `spl`, and `ctype`.
- A PDO driver for the database you use. Real usage is intended for MySQL/PDO.
- Composer dependencies installed in `php/` when running the PHP test suite.
- Optional: `cargo-php` for installing the extension into the active PHP
  installation and generating PHP stubs.

On macOS, this repository includes `.cargo/config.toml` with
`-undefined dynamic_lookup`, so Zend symbols are resolved by the PHP process when
the extension is loaded.

## Build

Build the extension in debug mode:

```sh
cargo build --features php-extension
```

Build an optimized release extension:

```sh
cargo build --release --features php-extension
```

The default feature set already includes `php-extension`, so this is equivalent:

```sh
cargo build --release
```

The resulting library is platform-specific:

- macOS: `target/release/librust_mysql_query_builder.dylib`
- Linux: `target/release/librust_mysql_query_builder.so`

Run the Rust rendering tests:

```sh
cargo test
```

Run the extension type check without executing a PHP process:

```sh
cargo check --features php-extension
```

## Install

### Option 1: Load by Absolute Path

Build the extension first, then add it to your PHP configuration:

```ini
extension=/absolute/path/to/target/release/librust_mysql_query_builder.dylib
```

Use `.so` instead of `.dylib` on Linux.

You can also test the extension without editing `php.ini`:

```sh
php -d extension=target/release/librust_mysql_query_builder.dylib -m
```

The loaded extension name is:

```php
extension_loaded('rust-mysql-query-builder');
```

### Option 2: Install with cargo-php

Install `cargo-php` once:

```sh
cargo install cargo-php --locked
```

Then install the release extension into the active PHP installation:

```sh
cargo php install --release
```

Use the same `php` and `php-config` binaries for build, install, and runtime.
Mismatched PHP versions can produce extensions that load incorrectly or not at
all.

## PHP Usage

Install the PHP dependencies if you use Composer autoloading:

```sh
cd php
composer install
```

Then instantiate the Rust-backed database adapter:

```php
<?php

use Kir\MySQL\Databases\RustMySQL;

$pdo = new PDO('mysql:host=localhost;dbname=test;charset=utf8mb4', 'user', 'pass');
$db = new RustMySQL($pdo);

$sql = (string) $db
	->select()
	->field('p.id')
	->field('p.name')
	->from('p', 'products')
	->where('p.active = ?', true)
	->orderBy('p.name');
```

The builder API is intentionally close to the PHP implementation. Query
execution still flows through PDO:

```php
$rows = $db
	->select()
	->field('*')
	->from('products')
	->where('active = ?', true)
	->fetchRows();
```

## Testing

Rust-only tests:

```sh
cargo test
```

PHP syntax checks for the Rust adapter classes:

```sh
find php/src/Rust php/src/Databases/RustMySQL.php php/tests/Rust \
	-type f -name '*.php' -print0 | xargs -0 -n1 php -l
```

Native adapter smoke test with a locally built debug extension:

```sh
php -d extension=target/debug/librust_mysql_query_builder.dylib \
	-r 'var_dump(class_exists("Kir\\MySQL\\Rust\\NativeSelect", false));'
```

To run the PHP test suite, install Composer dependencies in `php/` first:

```sh
cd php
composer install
php -d extension=../target/debug/librust_mysql_query_builder.dylib vendor/bin/phpunit -c tests.xml
```

The Rust-specific PHPUnit tests skip themselves when the native extension is not
loaded.

## Current Scope

This is not a full PDO replacement. The current Rust layer accelerates and
centralizes query-builder state and SQL rendering. Database connections,
transactions, prepared statements, result fetching, query logging, and PHP
callbacks remain in the PHP adapter layer.
