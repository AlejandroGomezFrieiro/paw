using PawUtau.Protocol;

namespace PawUtau.Engine;

/// <summary>A place of a phrase in a track.</summary>
public interface IPhrasePlace
{
    /// <summary>The hash of the content: phrases with the same hash sound the same.</summary>
    ulong Hash { get; }
    /// <summary>The key of this place on the wire (<see cref="PhraseKeys"/>), unique in the track.</summary>
    ulong Key { get; }
    double StartSec { get; }
}

/// <summary>The final sound of a phrase, with interleaved samples when it has two channels.</summary>
public sealed record PhraseSound(float[] Samples, byte Channels);

/// <summary>What the extension needs for a place of a phrase.</summary>
public enum Supply
{
    /// <summary>The extension has the sound, at the right time.</summary>
    Nothing,
    /// <summary>The sound is here, and must be sent.</summary>
    Send,
    /// <summary>The sound is not here any more, or never was: the phrase renders.</summary>
    Render,
}

/// <summary>
/// The final sounds of the phrases of a track, their states, and what the extension has of them. The oldest sounds go when
/// there are more than <paramref name="maxSamples"/> samples. The extension keeps what it got, so a sound that went is
/// needed again only for a place that the extension does not have. The caller holds the lock of the scheduler.
/// </summary>
public sealed class TrackSounds(long maxSamples)
{
    readonly Dictionary<ulong, PhraseSound> cache = new();
    /// <summary>The contents in the cache, the oldest first.</summary>
    readonly LinkedList<ulong> oldest = new();
    readonly Dictionary<ulong, byte> states = new();
    readonly Dictionary<ulong, double> sent = new();

    /// <summary>The state of the content <paramref name="hash"/> (<see cref="PhraseStateKind"/>).</summary>
    public byte this[ulong hash]
    {
        get => states.GetValueOrDefault(hash, PhraseStateKind.Pending);
        set => states[hash] = value;
    }

    /// <summary>The state of a place: final only when its sound was sent, for the time where the place is.</summary>
    public byte StateOf(IPhrasePlace place) =>
        this[place.Hash] == PhraseStateKind.Final && !WasSent(place) ? PhraseStateKind.Pending : this[place.Hash];

    /// <summary>The sound of a content, or null when it is not here.</summary>
    public PhraseSound? Of(ulong hash) => cache.GetValueOrDefault(hash);

    bool WasSent(IPhrasePlace place) => sent.TryGetValue(place.Key, out var at) && Math.Abs(at - place.StartSec) < 1e-6;

    public Supply Needs(IPhrasePlace place)
    {
        if (WasSent(place) && (cache.ContainsKey(place.Hash) || this[place.Hash] == PhraseStateKind.Final)) return Supply.Nothing;
        return cache.ContainsKey(place.Hash) ? Supply.Send : Supply.Render;
    }

    /// <summary>The final sound of <paramref name="place"/> goes to the extension now.</summary>
    public void Sent(IPhrasePlace place)
    {
        sent[place.Key] = place.StartSec;
        states[place.Hash] = PhraseStateKind.Final;
    }

    /// <summary>Keep the final sound of a content, and drop the oldest ones over the limit.</summary>
    public void Keep(ulong hash, PhraseSound sound)
    {
        Forget(hash);
        cache[hash] = sound;
        oldest.AddLast(hash);
        long total = cache.Values.Sum(s => (long)s.Samples.Length);
        while (total > maxSamples && oldest.First is { } first)
        {
            total -= cache[first.Value].Samples.Length;
            Forget(first.Value);
        }
    }

    /// <summary>Drop the sound of a content, which must render again.</summary>
    public void Forget(ulong hash)
    {
        if (cache.Remove(hash)) oldest.Remove(hash);
    }

    /// <summary>The extension does not have the sound of the place <paramref name="key"/>.</summary>
    public void Lost(ulong key) => sent.Remove(key);

    /// <summary>The extension drops the sound of every key that is not in the layout: forget that it was sent.</summary>
    public void Lay(IEnumerable<ulong> live)
    {
        var keys = live.ToHashSet();
        foreach (var key in sent.Keys.Where(k => !keys.Contains(k)).ToArray()) sent.Remove(key);
    }

    public void Clear()
    {
        cache.Clear();
        oldest.Clear();
        states.Clear();
        sent.Clear();
    }
}
