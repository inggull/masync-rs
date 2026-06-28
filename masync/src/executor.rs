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

const MAX_QUEUE: usize = 10000;
pub static SENDER: std::sync::Mutex<Option<Sender>> = std::sync::Mutex::new(None);

pub fn send(future: impl std::future::Future<Output = ()> + Send + 'static) {
    SENDER.lock().unwrap().as_ref().expect("Initialize executor first").send(future);
}

struct Task {
    future: std::sync::Mutex<Option<std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'static>>>>,
    sender: Sender,
}

impl Task {
    const WAKER_VTABLE: std::task::RawWakerVTable = std::task::RawWakerVTable::new(clone, wake, wake_by_ref, drop);
    pub fn waker(self: std::sync::Arc<Self>) -> std::task::Waker {
        let void_ptr = std::sync::Arc::into_raw(self) as *const ();
        let vtable = &Self::WAKER_VTABLE;
        unsafe { std::task::Waker::new(void_ptr, vtable) }
    }
}

fn root_poll(task: std::sync::Arc<Task>) {
    let waker = task.clone().waker();
    let mut ctx = std::task::Context::from_waker(&waker);
    let mut guard = task.future.lock().unwrap();
    if guard.is_some() {
        if let std::task::Poll::Ready(_) = guard.as_mut().unwrap().as_mut().poll(&mut ctx) {
            // `Future`가 준비된 경우 내부 `Future`를 `None`으로 변경하여 다시 폴링하여 패닉에 빠지는 것을 방지한다
            // println!("Root future is now completed");
            *guard = None;
        }
    } else {
        // println!("Root future is already completed");
    }
}

fn worker_thread(receiver: std::sync::Arc<std::sync::Mutex<std::sync::mpsc::Receiver<std::sync::Arc<Task>>>>) {
    loop {
        // `recv` 함수가 반환되는 순간 뮤텍스가 `unlock` 된다
        let task = receiver.lock().unwrap().recv();
        if let Ok(task) = task {
            root_poll(task);
        } else {
            break;
        }
    }
}

#[derive(Clone, Debug)]
pub struct Sender {
    sender: std::sync::mpsc::SyncSender<std::sync::Arc<Task>>,
}

impl Sender {
    pub fn send(&self, future: impl std::future::Future<Output = ()> + Send + 'static) {
        let task = std::sync::Arc::new(Task {
            future: std::sync::Mutex::new(Some(Box::pin(future))),
            sender: self.clone(),
        });
        self.send_task(task);
    }

    fn send_task(&self, task: std::sync::Arc<Task>) {
        self.sender.send(task).unwrap();
    }

    fn clone(&self) -> Self {
        Sender { sender: self.sender.clone() }
    }
}

pub struct Executor {
    worker_threads: Vec<std::thread::JoinHandle<()>>,
    sender: Option<Sender>,
}

impl Executor {
    pub fn new() -> Self {
        let num_threads = std::thread::available_parallelism().unwrap().get();
        let mut worker_threads = Vec::with_capacity(num_threads);
        // 전송 데이터의 과부화를 방지하기 위해서 지정된 크기의 버퍼를 가진 동기식 체널을 사용한다
        let (sender, receiver) = std::sync::mpsc::sync_channel(MAX_QUEUE);
        *SENDER.lock().unwrap() = Some(Sender { sender: sender.clone() });
        let sender = Sender { sender };
        let receiver = std::sync::Arc::new(std::sync::Mutex::new(receiver));
        for _ in 0..num_threads {
            let receiver_clone = receiver.clone();
            worker_threads.push(std::thread::spawn(move || worker_thread(receiver_clone)));
        }
        Self { worker_threads, sender: Some(sender) }
    }

    pub fn block_on<F>(&mut self, future: F) -> F::Output where F: std::future::Future + Send + 'static, F::Output: Send {
        let (sender, receiver) = std::sync::mpsc::channel();
        self.sender.as_ref().unwrap().send(async move {
            sender.send(future.await).unwrap();
        });
        receiver.recv().unwrap()
    }
}

impl Drop for Executor {
    fn drop(&mut self) {
        // `Sender`를 인위적으로 버리지 않으면 풀의 스레드에서 recv 대기 상태로 정지하기 때문에 메인 스레드는 첫 번째 join 함수를 호출한 후에 영원히 정지하게 된다
        // 구조체의 소유권을 빌리는 것 만으로 원하는 값을 소멸시키는 편법으로 `take` 함수를 사용한다
        SENDER.lock().unwrap().take();
        std::mem::drop(self.sender.take()); // `drop` 함수는 구조체의 소유권을 필요로 하기에 소유권이 변경되지 않게 `take` 함수를 사용한다
        while let Some(worker_thread) = self.worker_threads.pop() {
            let _ = worker_thread.join();
        }
    }
}

fn clone(void_ptr: *const ()) -> std::task::RawWaker {
    let original: std::sync::Arc<Task> = unsafe { std::sync::Arc::from_raw(void_ptr as _) };
    let cloned = original.clone();
    std::mem::forget(original);
    std::mem::forget(cloned);
    std::task::RawWaker::new(void_ptr, &Task::WAKER_VTABLE)
}

fn drop(void_ptr: *const ()) {
    let _: std::sync::Arc<Task> = unsafe { std::sync::Arc::from_raw(void_ptr as _) };
}

fn wake(void_ptr: *const ()) {
    let arc: std::sync::Arc<Task> = unsafe { std::sync::Arc::from_raw(void_ptr as _) };
    let sender = arc.sender.clone();
    sender.send_task(arc);
}

fn wake_by_ref(void_ptr: *const ()) {
    let arc: std::sync::Arc<Task> = unsafe { std::sync::Arc::from_raw(void_ptr as _) };
    arc.sender.send_task(arc.clone());
    // `arc`의 소유권을 가지지 않은 것 처럼 보여야 하기 때문에 `drop`이 호출되며 참조 카운트를 잃지 않도록 메모리를 미리 지운다
    std::mem::forget(arc)
}