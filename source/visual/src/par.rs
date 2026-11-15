//! Load-time work spread over threads: independent items (the frames of a
//! motion, the clips of a kit) computed on up to eight threads and returned
//! in their order, so the result is the same as a plain loop's.

/// `f(0..n)` on several threads, in order. The first error (by index) is
/// returned, as a loop would have returned it.
pub fn map_indexed<T, E, F>(n: usize, f: F) -> Result<Vec<T>, E>
where
    T: Send,
    E: Send,
    F: Fn(usize) -> Result<T, E> + Sync,
{
    let threads = std::thread::available_parallelism()
        .map_or(1, |t| t.get())
        .clamp(1, 8)
        .min(n.max(1));
    if threads <= 1 || n < 4 {
        return (0..n).map(f).collect();
    }
    let f = &f;
    // Work read ahead in the background stays below the game's thread.
    let low = audio::memory::this_thread_lowered();
    let mut parts: Vec<(usize, Result<T, E>)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|t| {
                scope.spawn(move || {
                    if low {
                        audio::memory::lower_this_thread();
                    }
                    (t..n)
                        .step_by(threads)
                        .map(|i| (i, f(i)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().expect("load worker"))
            .collect()
    });
    parts.sort_by_key(|(i, _)| *i);
    parts.into_iter().map(|(_, r)| r).collect()
}
