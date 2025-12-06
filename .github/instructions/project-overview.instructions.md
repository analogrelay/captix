---
applyTo: '**'
---

# Captix Project Overview

Captix is a development-time TCP proxy designed to provide the following features:

* Traffic Capture: Captix captures and logs TCP traffic between a client and server, allowing developers to analyze the data being transmitted.
* Traffic Replay: Captix can replay previously captured TCP traffic, enabling developers to test and debug applications under controlled conditions.
* Traffic Modification: Captix allows developers to modify TCP traffic on-the-fly, facilitating testing of different scenarios and edge cases.
* Fault-Injection: Captix can simulate network faults such as latency, packet loss, and connection drops to help developers test the resilience of their applications.
* User-Friendly Interface: Captix provides an intuitive interface for configuring and managing TCP proxies, making it easy for developers to use.

Captix also includes HTTP-specific support, and the ability to act as an HTTP or HTTPS proxy, making it a versatile tool for web application development and testing.
If provided with TLS certificates, Captix can intercept and decrypt HTTPS traffic, allowing for detailed inspection and modification of secure communications.

A running Captix server provides a REST API that can be used over Unix sockets (preferred) or TCP to manage proxies, capture sessions, provide decryption keys, and more.

## Projects

* `captiprox`: The core TCP proxy, which can be used as an application or a library. The core application is used to establish a single proxy instance, which may bind to multiple addresses but has a single fixed configuration.
* `captixd`: The Captix server application, which provides a REST API for managing multiple `captiprox` instances. This is the main entry point for users.
* `captixctl`: A command-line client for interacting with the `captixd` server API.

## Code Style

* Always use package manager commands (e.g., `cargo add`) to install new dependencies.
* Prefer importing symbols with `use` statements at the top of the file rather than inline imports EXCEPT for:
  * Tracing macros like `tracing::info!`, `tracing::error!`, etc. Keep these fully-qualified to make clear they are tracing calls.
  * Symbols that are only used in a very small scope (e.g., inside a single function) where an inline import improves readability.
* Prefer writing actual end-to-end tests in the `tests/` directory to ad-hoc testing or writing sample apps.
* Use `anyhow` for error handling in `captixd` and `captixctl` binaries.
* Error messages and logs should start with a lowercase letter and not end with punctuation.
* DO NOT write readme files. Humans will do that.
* Prefer validating "Plain Old Data" objects by deriving `PartialEq`, `Eq`, and `Debug` and constructing the full expected object in tests, rather than writing custom validation code.
  * For example, prefer this in tests:
    ```rust
    let expected = MyStruct {
        field1: "value".to_string(),
        field2: 42,
    };
    assert_eq!(actual, expected);
    ```
  * Rather than writing custom validation code like this:
    ```rust
    assert_eq!(actual.field1, "value");
    assert_eq!(actual.field2, 42);
    ```