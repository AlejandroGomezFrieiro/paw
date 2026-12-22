namespace PawUtau.Engine;

/// <summary>The renderer gave only silence for a phrase that asks for sound, also with an empty cache.</summary>
public sealed class SilentPhraseException() : Exception("the voice gives only silence for it");

/// <summary>
/// A render that does not keep a bad result. The renderers of OpenUtau read a phrase from their cache on disk when it is
/// there, so a phrase that failed or came as silence once would come so again for each new request.
///
/// The phrases share files of the cache (one for each phone), and OpenUtau skips a phone whose file is absent, with no
/// error. So each render shares a lock, and the cache of a phrase is emptied only while nothing renders.
/// </summary>
public static class FreshRender
{
    static readonly ReaderWriterLockSlim cache = new();

    /// <summary>The threads that wait to empty the cache of a phrase.</summary>
    public static int Waiting => cache.WaitingWriteCount;

    public static bool IsSilent(float[] samples) => !samples.Any(x => Math.Abs(x) > PhraseVolume.Silence);

    /// <summary>Run <paramref name="render"/>, which reads and writes the cache on disk, on this thread. No cache is emptied
    /// before it ends.</summary>
    public static T Shared<T>(Func<T> render)
    {
        cache.EnterReadLock();
        try { return render(); }
        finally { cache.ExitReadLock(); }
    }

    static void Alone(Action forget)
    {
        cache.EnterWriteLock();
        try { forget(); }
        finally { cache.ExitWriteLock(); }
    }

    /// <summary>
    /// The samples of a phrase. Silence where sound is <paramref name="expected"/> can come from the cache, so the phrase
    /// renders a second time after <paramref name="forget"/> emptied its cache. When that is silent too, or a render
    /// fails, the cache is emptied and the error goes on, so the next request renders the phrase again. A render that was
    /// stopped keeps its cache.
    /// </summary>
    public static float[]? Samples(Func<float[]?> render, bool expected, Action forget)
    {
        try
        {
            var samples = Shared(render);
            if (!expected || samples == null || !IsSilent(samples)) return samples;
            Alone(forget);
            samples = Shared(render);
            if (samples != null && IsSilent(samples)) throw new SilentPhraseException();
            return samples;
        }
        catch (Exception e) when (e is not OperationCanceledException)
        {
            Alone(forget);
            throw;
        }
    }
}
