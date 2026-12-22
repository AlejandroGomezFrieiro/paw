namespace PawUtau.Engine;

/// <summary>
/// The keys of the phrases of a track on the wire. A phrase has the hash of its content, and a chorus that comes again has
/// phrases with the same hash. The extension keeps the sound of a track by key, with one place for each, so each place
/// needs a key of its own: the first place of a content keeps the hash, and each later place gets a key made from the
/// hash and its number.
/// </summary>
public static class PhraseKeys
{
    /// <summary>The key of each phrase of a track, from the hashes of the phrases in the order of the song.</summary>
    public static ulong[] Of(IReadOnlyList<ulong> hashes)
    {
        var places = new Dictionary<ulong, ulong>();
        var keys = new ulong[hashes.Count];
        for (int i = 0; i < keys.Length; i++)
        {
            places.TryGetValue(hashes[i], out var before);
            places[hashes[i]] = before + 1;
            keys[i] = before == 0 ? hashes[i] : Mixed(hashes[i] + before * 0x9E3779B97F4A7C15);
        }
        return keys;
    }

    static ulong Mixed(ulong x)
    {
        x = (x ^ (x >> 30)) * 0xBF58476D1CE4E5B9;
        x = (x ^ (x >> 27)) * 0x94D049BB133111EB;
        return x ^ (x >> 31);
    }
}
