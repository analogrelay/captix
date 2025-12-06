use tokio::sync::oneshot::{Receiver, Sender};

/// Context provided to a worker for lifecycle management
pub struct WorkerContext<T> {
    shutdown_rx: Receiver<()>,
    metadata_tx: Option<Sender<T>>,
}

impl<T> WorkerContext<T> {
    /// Signal that the worker has started and provide its metadata
    ///
    /// This must be called exactly once before the worker begins its main loop.
    /// After calling this, the Worker::spawn() call will return with the metadata.
    pub fn signal_started(mut self, metadata: T) -> WorkerHandle {
        if let Some(tx) = self.metadata_tx.take() {
            let _ = tx.send(metadata);
        }
        WorkerHandle {
            shutdown_rx: self.shutdown_rx,
        }
    }
}

/// Handle for waiting for shutdown in a worker
pub struct WorkerHandle {
    shutdown_rx: Receiver<()>,
}

impl WorkerHandle {
    /// Wait for a shutdown signal
    ///
    /// This is an async function that resolves when shutdown is requested.
    /// Use this in select! loops or await it directly.
    pub async fn wait_for_shutdown(&mut self) {
        let _ = (&mut self.shutdown_rx).await;
    }

    /// Try to check if shutdown has been signaled without blocking
    ///
    /// Returns true if shutdown has been signaled, false otherwise.
    pub fn is_shutdown_signaled(&mut self) -> bool {
        self.shutdown_rx.try_recv().is_ok()
    }
}

/// A generic worker with lifecycle management support
pub struct Worker<T> {
    /// Handle to the worker task
    handle: tokio::task::JoinHandle<anyhow::Result<()>>,
    /// Channel to signal graceful shutdown
    shutdown_tx: Option<Sender<()>>,
    /// Metadata about the worker (e.g., bound address, ID, etc.)
    metadata: T,
}

impl<T: Send + 'static> Worker<T> {
    /// Create a new worker by spawning a task
    ///
    /// The spawned task receives a WorkerContext and should call signal_started() when ready,
    /// then use the returned WorkerHandle to wait for shutdown signals.
    pub async fn spawn<F, Fut>(worker_fn: F) -> anyhow::Result<Self>
    where
        F: FnOnce(WorkerContext<T>) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = anyhow::Result<()>> + Send + 'static,
    {
        let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel();
        let (metadata_tx, metadata_rx) = tokio::sync::oneshot::channel();

        let context = WorkerContext {
            shutdown_rx,
            metadata_tx: Some(metadata_tx),
        };

        let handle = tokio::spawn(worker_fn(context));

        // Wait for the worker to send back its metadata
        let metadata = metadata_rx
            .await
            .map_err(|_| anyhow::anyhow!("failed to receive metadata from worker task"))?;

        Ok(Self {
            handle,
            shutdown_tx: Some(shutdown_tx),
            metadata,
        })
    }

    /// Gets a reference to the worker's metadata
    pub fn metadata(&self) -> &T {
        &self.metadata
    }

    /// Initiates shutdown of the worker, but does not wait for it to complete.
    /// Call [`stop`](Self::stop) to wait for shutdown to finish, or call this and then [`wait`](Self::wait) to wait for shutdown.
    pub fn shutdown(&mut self) -> anyhow::Result<()> {
        let Some(tx) = self.shutdown_tx.take() else {
            // Shutdown already initiated
            return Ok(());
        };
        tx.send(())
            .map_err(|_| anyhow::anyhow!("failed to send shutdown signal"))?;
        Ok(())
    }

    /// Stop the worker gracefully and wait for it to complete
    pub async fn stop(mut self) -> anyhow::Result<()> {
        // Send shutdown signal
        self.shutdown()?;

        // Wait for the worker to shut down
        self.handle
            .await
            .map_err(|e| anyhow::anyhow!("worker task join error: {}", e))??;

        Ok(())
    }

    /// Wait for the worker to complete (typically runs forever unless some other thread initiates shutdown)
    pub async fn wait(self) -> anyhow::Result<()> {
        self.handle
            .await
            .map_err(|e| anyhow::anyhow!("worker task join error: {}", e))??;
        Ok(())
    }

    /// Gets a boolean indicating if the worker is still running
    /// This does not guarantee that the worker is running because it may be shutting down right now.
    /// But if it returns false, the worker is definitely not running.
    pub fn running(&self) -> bool {
        !self.handle.is_finished()
    }
}
