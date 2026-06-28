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

#[masync::main]
async fn main() {
    println!("start");
    // 만약 `std::thread::sleep` 함수를 대신 사용하면, `Receiver`의 `run` 함수가 돌아가는 메인 스레드 전체가 막힌다
    masync::sleep(std::time::Duration::from_secs(3)).await;
    println!("end");
}