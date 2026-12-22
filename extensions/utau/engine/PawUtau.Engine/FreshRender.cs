namespace PawUtau.Engine;

/// <summary>The renderer gave only silence for a phrase whose curves ask for sound, also with an empty cache.</summary>
public sealed class SilentPhraseException() : Exception("the voice gives only silence for it");

/// <summary>
/// A render that does not keep a bad result. The renderers of OpenUtau read a phrase from their cache on disk when it is
/// there, so a phrase that failed or came as silence once would come so again for each new request.
/// </summary>
public static class FreshRender
{
    /// <summary>The highest sample that nobody hears: 80 dB under full scale. The extension uses the same.</summary>
    const float Silence = 1e-4f;

    public static bool IsSilent(float[] samples) => !samples.Any(x => Math.Abs(x) > Silence);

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
            var samples = render();
            if (!expected || samples == null || !IsSilent(samples)) return samples;
            forget();
            samples = render();
            if (samples != null && IsSilent(samples)) throw new SilentPhraseException();
            return samples;
        }
        catch (Exception e) when (e is not OperationCanceledException)
        {
            forget();
            throw;
        }
    }
}
