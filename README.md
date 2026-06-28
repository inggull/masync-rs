# masync-rs

러스트 멀티스레딩 비동기 실행기입니다.

## Example

### With macro

```rust
#[masync::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send>> {
    println!("Hello, world!");
    Ok(())
}
```

### Without macro

```rust
fn main() -> Result<(), Box<dyn std::error::Error + Send>> {
    let mut executor = masync::Executor::new();
    executor.block_on(async_main())
}

async fn async_main() -> Result<(), Box<dyn std::error::Error + Send>> {
    println!("Hello, world!");
    Ok(())
}
```
