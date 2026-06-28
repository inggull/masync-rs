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
    let mut handles = Vec::with_capacity(3);
    for id in 1..=3 {
        handles.push(masync::spawn(foo(id)));
    }
    let mut outputs = Vec::with_capacity(3);
    for handle in handles {
        if let Some(val) = handle.await {
            outputs.push(val);
        }
    }
    println!("outputs: {:?}", outputs);
    // 패닉 테스트
    println!("output: {:?}", masync::spawn(async { panic!(); }).await);
}