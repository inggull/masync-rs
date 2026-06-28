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

pub struct Timer {
    status: std::sync::Arc<std::sync::Mutex<Status<()>>>,
}

impl std::future::Future for Timer {
    type Output = ();
    fn poll(self: std::pin::Pin<&mut Self>, ctx: &mut std::task::Context<'_>) -> std::task::Poll<Self::Output> {
        let mut status = self.status.lock().unwrap();
        match status.as_ref() {
            Status::None => {
                // 웨이커가 등록되지 않은 경우이므로 웨이커를 등록한다
                *status = Status::Awaited(ctx.waker().clone());
                std::task::Poll::Pending
            }
            Status::Awaited(waker) => {
                // 타이머가 다른 태스크로 이동할 경우 그 컨텍스트에 맞는 새로운 웨이커가 필요하기 때문에
                // 타이머의 웨이커가 현재 컨텍스트의 웨이커와 깨우는 대상이 다르다면 타이머의 웨이커를 현재 컨텍스트의 것으로 갱신해야 한다
                // 또한 웨이커의 무분별한 복제를 방지하기 위해서도 필요하다
                if waker.will_wake(ctx.waker()) == false {
                    *status = Status::Awaited(ctx.waker().clone());
                }
                std::task::Poll::Pending
            }
            Status::Ready(_) => {
                *status = Status::Done;
                std::task::Poll::Ready(())
            }
            Status::Done => unreachable!("future is not polled again after ready"),
        }
    }
}

// 실행기가 속해 있는 스레드의 `std::thread::sleep` 함수에 의해 실행기의 태스크 수신과 폴링 사이클이 막히지 않도록 논브로킹 비동기 타이머를 만든다
pub fn sleep(duration: std::time::Duration) -> Timer {
    let status = std::sync::Arc::new(std::sync::Mutex::new(Status::None));
    let status_clone = status.clone();
    std::thread::spawn(move || {
        std::thread::sleep(duration);
        // 타이머가 완료되었지만 그 전에 타이머가 만료되었을 수 있으므로(제한 시간 안에 `TimeoutFuture`가 준비된 경우)
        // `Status::Awaited` 상태에서만 타이머를 준비 상태로 변경하고 타이머가 현재 속해 있는 태스크를 깨운다
        let mut status = status_clone.lock().unwrap();
        if let Status::Awaited(waker) = status.replace(Status::Ready(Some(()))) {
            waker.wake();
        }
    });
    Timer { status }
}

// 비동기 함수나 블록에 제한 시간을 걸 수 있게 하는 상위 `Future`를 구현한다
pub struct TimeoutFuture<F> {
    timer: std::pin::Pin<Box<Timer>>,
    future: std::pin::Pin<Box<F>>,
}

impl<F> std::future::Future for TimeoutFuture<F> where F: std::future::Future {
    type Output = Option<F::Output>;
    fn poll(mut self: std::pin::Pin<&mut Self>, ctx: &mut std::task::Context<'_>) -> std::task::Poll<Self::Output> {
        // 타이머가 완료되었으면 `Future`를 취소하고 `None` 값을 리턴한다
        if self.timer.as_mut().poll(ctx).is_ready() {
            // `Future`를 취소하려면 단순히 다시 폴링하지만 않으면 된다
            // 따라서 이미 만료된 `Future`를 폴링하는 것을 원하지 않기 때문에 `Future`에 빈 웨이커를 전달한다
            let _ = self.future.as_mut().poll(&mut std::task::Context::from_waker(&mut std::task::Waker::noop()));
            return std::task::Poll::Ready(None);
        }
        // 타이머가 완료되지 않은 상태에서 `Future`가 완료되었다면 타이머에 빈 웨이커를 전달하고 `Future`의 반환 값을 반환한다
        if let std::task::Poll::Ready(output) = self.future.as_mut().poll(ctx) {
            let _ = self.timer.as_mut().poll(&mut std::task::Context::from_waker(&mut std::task::Waker::noop()));
            return std::task::Poll::Ready(Some(output));
        }
        // `Timer`도 `Future`도 완료되지 않은 상태이므로 `Poll::Pending`을 반환한다
        std::task::Poll::Pending
    }
}

pub fn timeout<F>(duration: std::time::Duration, future: F) -> TimeoutFuture<F> where F: std::future::Future {
    TimeoutFuture { timer: Box::pin(sleep(duration)), future: Box::pin(future) }
}