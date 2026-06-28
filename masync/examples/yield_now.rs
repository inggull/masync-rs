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

async fn foo(id: i32) -> i32 {
    println!("start {id}");
    masync::sleep(std::time::Duration::from_secs(3)).await;
    println!("end {id}");
    return id;
}

#[masync::main]
async fn main() {
    let handle1 = masync::spawn(async {
        // 루트 `Future`가 `Pending`을 한 번만 반환하게 해서 `foo(2)` 함수가 `foo(1)` 함수보다 먼저 실행되게 한다
        masync::yield_now().await;
        foo(1).await
    });
    let handle2 = masync::spawn(foo(2));
    println!("output: {:?}", handle1.await);
    println!("output: {:?}", handle2.await);
}