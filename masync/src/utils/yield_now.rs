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

use super::Status;

// 현재 루트 `Future`를 `Pending`해서 다른 루트 `Future`에게 실행 기회를 넘겨주는 총 두 번만 폴링되는 `Future`를 구현한다
pub struct OnceFuture {
    // 자신 이외의 다른 영역에서 상태 변수에 접근하지 않으므로 뮤텍스를 사용하지 않아도 된다
    status: Status<()>,
}

impl std::future::Future for OnceFuture {
    type Output = ();
    fn poll(mut self: std::pin::Pin<&mut Self>, ctx: &mut std::task::Context<'_>) -> std::task::Poll<Self::Output> {
        match self.status.as_ref() {
            Status::None => {
                self.status = Status::Ready(None);
                ctx.waker().wake_by_ref();
                std::task::Poll::Pending
            }
            Status::Awaited(_) => unreachable!("this future cannot have await status"),
            Status::Ready(_) => {
                self.status = Status::Done;
                std::task::Poll::Ready(())
            }
            Status::Done => unreachable!("this future is not polled again after ready"),
        }
    }
}

pub fn yield_now() -> OnceFuture {
    OnceFuture { status: Status::None }
}