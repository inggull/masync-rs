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

// 두 개의 `Future`를 인수로 받아서 가장 먼저 끝난 것만 반환하는 `Future`를 구현한다
pub enum Either<L, R> {
    Left(L),
    Right(R),
}

pub struct Select<L, R> {
    future1: std::pin::Pin<Box<L>>,
    future2: std::pin::Pin<Box<R>>,
}

impl<L, R> std::future::Future for Select<L, R> where L: std::future::Future, R: std::future::Future {
    // `L::Output` 또는 `R::Output`
    type Output = Either<L::Output, R::Output>;
    fn poll(mut self: std::pin::Pin<&mut Self>, ctx: &mut std::task::Context<'_>) -> std::task::Poll<Self::Output> {
        // 왼쪽 `Future`가 완료 되었으면 오른쪽 `Future`를 취소하고 `Either(A::Output)`를 리턴한다
        if let std::task::Poll::Ready(output) = self.future1.as_mut().poll(ctx) {
            // `Future`를 취소하려면 단순히 다시 폴링하지만 않으면 된다
            // 따라서 이미 만료된 `Future`를 폴링하는 것을 원하지 않기 때문에 하위 `Future`에 빈 웨이커를 전달한다
            let _ = self.future2.as_mut().poll(&mut std::task::Context::from_waker(&mut std::task::Waker::noop()));
            return std::task::Poll::Ready(Either::Left(output));
        }
        // 오른쪽 `Future`가 완료 되었으면 왼쪽 `Future`를 취소하고 `Either(A::Output)`를 리턴한다
        if let std::task::Poll::Ready(output) = self.future2.as_mut().poll(ctx) {
            // `Future`를 취소하려면 단순히 다시 폴링하지만 않으면 된다
            // 따라서 이미 만료된 `Future`를 폴링하는 것을 원하지 않기 때문에 하위 `Future`에 빈 웨이커를 전달한다
            let _ = self.future1.as_mut().poll(&mut std::task::Context::from_waker(&mut std::task::Waker::noop()));
            return std::task::Poll::Ready(Either::Right(output));
        }
        // 왼쪽 `Future`도 오른쪽 `Future`도 완료되지 않은 상태이므로 `Poll::Pending`을 반환한다
        std::task::Poll::Pending
    }
}

pub fn select<L, R>(left_future: L, right_future: R) -> Select<L, R> where L: std::future::Future, R: std::future::Future {
    Select { future1: Box::pin(left_future), future2: Box::pin(right_future) }
}