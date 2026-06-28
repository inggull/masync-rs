// 같은 종류의 `Future` 여러 개를 반환 값에 상관 없이 빠르게 기다리기 위해서는 묶어서 연속적으로 호출해야 한다
pub struct FastFutures<F> where F: std::future::Future {
    futures: Vec<std::pin::Pin<Box<F>>>,
}

impl<F> std::future::Future for FastFutures<F> where F: std::future::Future {
    type Output = ();
    fn poll(mut self: std::pin::Pin<&mut Self>, ctx: &mut std::task::Context<'_>) -> std::task::Poll<Self::Output> {
        // `retain_mut` 함수는 벡터의 요소를 인수로 받고 불리언을 반환하는 클로져를 전달 받아서 `false`를 반환한 요소를 제거하는 최적화된 표준 벡터 라이브러리 함수이다
        self.futures.retain_mut(|future| {
            // `Future`를 폴링하고 준비 상태라면 `false`를 반환하여 벡터에서 제거한다
            future.as_mut().poll(ctx).is_pending()
        });
        // `Futures`가 전부 폴링이 완료되어서 비어있다면 준비 상태를 반환한다
        if self.futures.is_empty() {
            std::task::Poll::Ready(())
        } else {
            std::task::Poll::Pending
        }
    }
}

pub fn make_fast_futures<F>(futures: Vec<F>) -> FastFutures<F> where F: std::future::Future {
    FastFutures { futures: futures.into_iter().map(Box::pin).collect() }
}

// 같은 종류의 `Future` 여러 개를 동시에 반환 받기 위해서는 묶어서 연속적으로 호출해야 한다
pub struct Futures<F> where F: std::future::Future {
    futures: Vec<(std::pin::Pin<Box<F>>, std::pin::Pin<Box<Option<F::Output>>>)>,
}

impl<F> std::future::Future for Futures<F> where F: std::future::Future {
    type Output = Vec<F::Output>;
    fn poll(mut self: std::pin::Pin<&mut Self>, ctx: &mut std::task::Context<'_>) -> std::task::Poll<Self::Output> {
        let mut all_done = true;
        for (future, output) in &mut self.futures {
            if output.is_none() {
                // `Future`의 반환 값이 아직 등록이 안된 경우에 해당 `Future`를 폴링한다
                if let std::task::Poll::Ready(value) = future.as_mut().poll(ctx) {
                    std::mem::swap(output,  &mut Box::pin(Some(value)));
                } else {
                    all_done = false;
                }
            }
        }
        // `Futures`가 전부 폴링이 완료되었다면 반환 값들을 벡터로 묶어서 반환한다
        if all_done {
            let mut outputs = Vec::new();
            for (_, output) in &mut self.futures {
                // `<F as Future>::Output` 타입은 `Unpin`을 구현하지 못하게 강제되어 있기 때문에 안전한 범위 내에서 강제로 핀을 해제해야 한다
                unsafe { outputs.push(output.as_mut().get_unchecked_mut().take().unwrap()); }
            }
            std::task::Poll::Ready(outputs)
        } else {
            std::task::Poll::Pending
        }
    }
}

pub fn make_futures<F>(futures: Vec<F>) -> Futures<F> where F: std::future::Future {
    Futures { futures: futures.into_iter().map(|future| (Box::pin(future), Box::pin(None))).collect() }
}