//! Runs a few futures together on the caller's task (no spawn, so they may borrow).

use std::future::Future;
use std::pin::Pin;
use std::task::Poll;

/// Polls the futures together, at most `toi_da` at a time, and returns their outputs in order.
pub async fn chay_song_song<T, F: Future<Output = T>>(fs: Vec<F>, toi_da: usize) -> Vec<T> {
    let mut ra = Vec::with_capacity(fs.len());
    let mut it = fs.into_iter().peekable();
    while it.peek().is_some() {
        let mut lo: Vec<Option<Pin<Box<F>>>> = it
            .by_ref()
            .take(toi_da.max(1))
            .map(|f| Some(Box::pin(f)))
            .collect();
        let mut kq: Vec<Option<T>> = (0..lo.len()).map(|_| None).collect();
        std::future::poll_fn(|cx| {
            let mut xong = true;
            for (f, k) in lo.iter_mut().zip(kq.iter_mut()) {
                if let Some(p) = f {
                    match p.as_mut().poll(cx) {
                        Poll::Ready(v) => {
                            *k = Some(v);
                            *f = None;
                        }
                        Poll::Pending => xong = false,
                    }
                }
            }
            if xong { Poll::Ready(()) } else { Poll::Pending }
        })
        .await;
        ra.extend(kq.into_iter().flatten());
    }
    ra
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn outputs_keep_the_order_and_each_batch_runs_together() {
        let dang_chay = std::sync::atomic::AtomicUsize::new(0);
        let cao_nhat = std::sync::atomic::AtomicUsize::new(0);
        let fs: Vec<_> = (0..10usize)
            .map(|i| {
                let (d, c) = (&dang_chay, &cao_nhat);
                async move {
                    let n = d.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                    c.fetch_max(n, std::sync::atomic::Ordering::SeqCst);
                    tokio::task::yield_now().await;
                    d.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                    i * 2
                }
            })
            .collect();
        let ra = chay_song_song(fs, 4).await;
        assert_eq!(ra, (0..10).map(|i| i * 2).collect::<Vec<_>>());
        assert_eq!(cao_nhat.load(std::sync::atomic::Ordering::SeqCst), 4);
    }
}
