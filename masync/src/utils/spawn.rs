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

pub struct JoinHandle<F> where F: std::future::Future {
    status: std::sync::Arc<std::sync::Mutex<Status<F::Output>>>,
}

// 스레드를 비동기로 기다려야지만 다른 `Future`의 풀링이 막히지 않는다
impl<F> std::future::Future for JoinHandle<F> where F: std::future::Future {
    type Output = Option<F::Output>;
    fn poll(self: std::pin::Pin<&mut Self>, ctx: &mut std::task::Context<'_>) -> std::task::Poll<Self::Output> {
        let mut status = self.status.lock().unwrap();
        match status.as_mut() {
            Status::None => {
                *status = Status::Awaited(ctx.waker().clone());
                std::task::Poll::Pending
            }
            Status::Awaited(waker) => {
                if waker.will_wake(ctx.waker()) == false {
                    *status = Status::Awaited(ctx.waker().clone());
                }
                std::task::Poll::Pending
            }
            Status::Ready(value) => {
                std::task::Poll::Ready(value.take())
            }
            // `Future`을 전달한 스레드에서 패닉에 빠진 것이므로 `None`을 반환한다
            Status::Done => std::task::Poll::Ready(None),
        }
    }
}

struct PanicHandler<T> {
    status: std::sync::Arc<std::sync::Mutex<Status<T>>>
}

impl<T> Drop for PanicHandler<T> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            // 현재 스레드가 패닉에 빠졌다면 수신하는 `Future`에게 `Done` 상태를 전달하고 해당 `Future`을 깨울 필요성이 있다면 깨운다
            if let Status::Awaited(waker) = self.status.lock().unwrap().replace(Status::Done) {
                waker.wake();
            }
        }
    }
}

pub fn spawn<F>(future: F) -> JoinHandle<F> where F: std::future::Future + Send + Sync + 'static, F::Output: Send {
    let status = std::sync::Arc::new(std::sync::Mutex::new(Status::None));
    let status_clone = status.clone();
    crate::executor::send(async move {
        let _panic_handler = PanicHandler::<F::Output> { status: status_clone.clone() };
        let output = future.await;
        // 스레드 풀로 보낸 `Future`가 반환되면 수신하는 `Future`에게 반환 값을 전달하고 해당 `Future`을 깨울 필요성이 있다면 깨운다
        if let Status::Awaited(waker) = status_clone.lock().unwrap().replace(Status::Ready(Some(output))) {
            waker.wake();
        }
    });
    JoinHandle { status }
}