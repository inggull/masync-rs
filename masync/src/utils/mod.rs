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

enum Status<T> {
    None,
    Awaited(std::task::Waker),
    Ready(Option<T>),
    Done,
}

// `Status`의 소유권 문제를 해결하기 위해 전용 함수를 사용한다
impl<T> Status<T> {
    fn as_ref(&self) -> &Status<T> {
        self
    }

    fn as_mut(&mut self) -> &mut Status<T> {
        self
    }

    // 상태를 갱신 할 때 이전의 상태를 반환하는 함수이다
    fn replace(&mut self, status: Self) -> Status<T> {
        std::mem::replace(self, status)
    }
}

pub mod time;
pub mod futures;
pub mod select;
pub mod yield_now;
pub mod spawn;
pub mod net;