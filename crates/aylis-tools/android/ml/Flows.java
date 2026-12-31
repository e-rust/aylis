// Gerado pelo Aylis: as funções suspensas e os fluxos do Kotlin, vistos do Java.
package dev.aylis.ml;

import com.google.mlkit.genai.common.DownloadCallback;
import com.google.mlkit.genai.common.DownloadStatus;
import java.util.concurrent.CancellationException;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutionException;
import kotlin.Unit;
import kotlin.coroutines.Continuation;
import kotlin.coroutines.CoroutineContext;
import kotlin.coroutines.intrinsics.IntrinsicsKt;
import kotlinx.coroutines.Dispatchers;
import kotlinx.coroutines.Job;
import kotlinx.coroutines.JobKt;
import kotlinx.coroutines.flow.Flow;
import kotlinx.coroutines.flow.FlowCollector;

final class Flows {
    interface Suspend<T> {
        Object call(Continuation<? super T> next) throws Exception;
    }

    interface Each<T> {
        /** false: chega. */
        boolean on(T value) throws Exception;
    }

    private static final class Enough extends CancellationException {}

    private Flows() {}

    /** Chama uma função suspensa e espera; interromper a thread cancela. */
    static <T> T wait(Suspend<T> function) throws Exception {
        final CountDownLatch done = new CountDownLatch(1);
        final Object[] result = new Object[1];
        final Job job = JobKt.Job(null);
        final CoroutineContext context = Dispatchers.getIO().plus(job);
        Object now = function.call(new Continuation<T>() {
            @Override
            public CoroutineContext getContext() {
                return context;
            }

            @Override
            public void resumeWith(Object value) {
                result[0] = value;
                done.countDown();
            }
        });
        if (now != IntrinsicsKt.getCOROUTINE_SUSPENDED()) {
            result[0] = now;
        } else {
            try {
                done.await();
            } catch (InterruptedException e) {
                job.cancel(null);
                throw e;
            }
        }
        return open(result[0]);
    }

    /** O valor de um kotlin.Result. */
    @SuppressWarnings("unchecked")
    private static <T> T open(Object value) throws Exception {
        try {
            kotlin.ResultKt.throwOnFailure(value);
        } catch (Throwable e) {
            throw e instanceof Exception ? (Exception) e : new ExecutionException(e);
        }
        return (T) value;
    }

    /** Passa por `flow` até o fim ou até o `each` não querer mais. */
    static <T> void each(final Flow<? extends T> flow, final Each<T> each) throws Exception {
        final Exception[] failure = new Exception[1];
        try {
            wait(new Suspend<Unit>() {
                @Override
                public Object call(Continuation<? super Unit> next) {
                    return flow.collect(new FlowCollector<T>() {
                        @Override
                        public Object emit(T value, Continuation<? super Unit> next) {
                            try {
                                if (each.on(value)) {
                                    return Unit.INSTANCE;
                                }
                            } catch (Exception e) {
                                failure[0] = e;
                            }
                            throw new Enough();
                        }
                    }, next);
                }
            });
        } catch (Enough e) {
            // O each parou.
        }
        if (failure[0] != null) {
            throw failure[0];
        }
    }

    static void download(Flow<DownloadStatus> flow, final DownloadCallback progress) throws Exception {
        each(flow, new Each<DownloadStatus>() {
            @Override
            public boolean on(DownloadStatus s) throws Exception {
                if (s instanceof DownloadStatus.DownloadStarted) {
                    progress.onDownloadStarted(((DownloadStatus.DownloadStarted) s).getBytesToDownload());
                } else if (s instanceof DownloadStatus.DownloadProgress) {
                    progress.onDownloadProgress(((DownloadStatus.DownloadProgress) s).getTotalBytesDownloaded());
                } else if (s instanceof DownloadStatus.DownloadFailed) {
                    throw ((DownloadStatus.DownloadFailed) s).getE();
                }
                return !(s instanceof DownloadStatus.DownloadCompleted);
            }
        });
    }
}
