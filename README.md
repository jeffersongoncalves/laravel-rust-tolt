![Laravel Rust Tolt](banners/laravel-rust-tolt.png)

# Laravel Rust Tolt

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-tolt?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-tolt/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-tolt/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-tolt/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-tolt?style=flat-square)](LICENSE.md)

[Tolt](https://tolt.com) affiliate API client for [Laravel for Rust](https://laravel.com/rust): programs, partners, customers, clicks, links, commissions, transactions and promotion codes. Built on the framework's HTTP client — `laravel::http::client::fake()` works in your tests.

Rust port of [jeffersongoncalves/laravel-tolt](https://github.com/jeffersongoncalves/laravel-tolt).

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-tolt = { git = "https://github.com/jeffersongoncalves/laravel-rust-tolt" }
```

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(laravel_rust_tolt::ToltServiceProvider);
    })
```

## Configuration

| Env | Default | Meaning |
|---|---|---|
| `TOLT_API_KEY` | — | Bearer token |
| `TOLT_PROGRAM_ID` | — | Added to every `list` call (and partner `create`) unless the call sets `program_id` |
| `TOLT_BASE_URL` | `https://api.tolt.com/v1` | |

## Usage

Collections are `Resource`s with `list(query)`, `get(id)`, `create(data)`, `update(id, data)` (PUT) and `delete(id)`:

```rust
use laravel::container::Inject;
use laravel_rust_tolt::{Tolt, ToltError};
use serde_json::json;

async fn example(tolt: Inject<Tolt>) -> Result<(), ToltError> {
    tolt.list_programs().await?;
    tolt.partners().create(json!({ "email": "ada@acme.com", "first_name": "Ada" })).await?;
    tolt.create_click(json!({ "partner_id": "part_1", "page": "/pricing" })).await?;
    tolt.customers().create(json!({ "email": "bob@acme.com", "partner_id": "part_1" })).await?;
    tolt.transactions().create(json!({ "customer_id": "cus_1", "amount": 4900 })).await?;
    tolt.refund_transaction("txn_1").await?;
    tolt.commissions().list(json!({ "status": "pending" })).await?;
    tolt.promotion_codes().list(json!({})).await?;
    Ok(())
}
```

Collections: `partners`, `customers`, `links`, `commissions`, `transactions`, `promotion_codes`. Every call returns `serde_json::Value`; `ToltError` is `Api { status, message }` or `Http`.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
