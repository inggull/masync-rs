// Copyright 2025 Junseop Weon

// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at

//     http://www.apache.org/licenses/LICENSE-2.0

// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

async fn factorial(n: i32) -> i32 {
    if n == 0 {
        1
    } else {
        // Go의 코루틴은 일반 함수가 서로를 호출할 때처럼 스택에 고정된 함수를 호출 할 수 있지만
        // Rust에서는 비동기 함수 안의 비동기 함수를 `Future` 구조체 안의 고정된 크기로 할당된 또 다른 `Future` 구조체에서 호출하게 된다
        // 하지만 비동기 함수가 재귀적일 경우 크기가 무한대가 되기 때문에 `Future` 구조체를 동적으로 할당해야한다
        n * Box::pin(factorial(n - 1)).await
    }
}

#[masync::main]
async fn main() {
    println!("4!: {}", factorial(4).await);
}