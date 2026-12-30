using System.Collections.Concurrent;
using System.Reflection;
using OpenUtau.Api;
using OpenUtau.Core;
using OpenUtau.Core.DiffSinger;
using OpenUtau.Core.Ustx;
using Log = Serilog.Log;

namespace PawUtau.Engine;

/// <summary>
/// The phonemes that a DiffSinger phonemizer gives one word with a voicebank, asked without a render: the dictionary of the
/// voicebank, then the model of the language (`DiffSingerBasePhonemizer.LoadG2p`). A note with words of its own
/// (<see cref="WordPiece"/>) gets them as the phonetic hint of its lyric.
/// </summary>
static class WordG2p
{
    const BindingFlags Hidden = BindingFlags.NonPublic | BindingFlags.Instance;
    static readonly FieldInfo tokensField = typeof(DiffSingerBasePhonemizer).GetField("phonemeTokens", Hidden)
        ?? throw new MissingMemberException("OpenUtau.Core internal changed, cannot find DiffSingerBasePhonemizer.phonemeTokens");
    static readonly MethodInfo loadMethod = typeof(DiffSingerBasePhonemizer).GetMethod("LoadG2p", Hidden)
        ?? throw new MissingMemberException("OpenUtau.Core internal changed, cannot find DiffSingerBasePhonemizer.LoadG2p");
    static readonly PropertyInfo cacheProp = typeof(G2pPack).GetProperty("PredCache", Hidden)
        ?? throw new MissingMemberException("OpenUtau.Core internal changed, cannot find G2pPack.PredCache");

    public static void SelfCheck() { _ = tokensField; _ = loadMethod; _ = cacheProp; }

    /// <summary>The dictionary of each phonemizer and voicebank, with the singer object that it was read for. A rescan of the
    /// voicebanks makes new singer objects.</summary>
    static readonly ConcurrentDictionary<(Type, string), (USinger Singer, IG2p? G2p)> kept = new();

    /// <summary>The lyric of a note that sings <paramref name="pieces"/>, as OpenUtau reads it: its text with its phonemes in
    /// brackets, or `+~` when its syllables have no phoneme, so that the vowel before goes on. The text alone when the
    /// phonemizer has no dictionary, or a word has no phonemes in it.</summary>
    public static string Lyric(UTrack track, string? phonemizerName, string text, IReadOnlyCollection<WordPiece> pieces)
    {
        var type = PhonemizerFactory.GetAll().FirstOrDefault(f => f.name == phonemizerName)?.type ?? track.Phonemizer?.GetType();
        if (type == null || G2pOf(type, track.Singer) is not { } g2p) return text;
        var phonemes = WordPhonemes.Of(pieces, word => g2p.Query(word) ?? g2p.Query(word.ToLowerInvariant()), g2p.IsVowel);
        if (phonemes == null) return text;
        return phonemes.Length > 0 ? $"{text}[{string.Join(' ', phonemes)}]" : "+~";
    }

    static IG2p? G2pOf(Type type, USinger? singer)
    {
        if (singer?.Location == null || !typeof(DiffSingerBasePhonemizer).IsAssignableFrom(type)) return null;
        var key = (type, singer.Id);
        if (kept.TryGetValue(key, out var known) && ReferenceEquals(known.Singer, singer)) return known.G2p;
        IG2p? g2p = null;
        try { g2p = Load(type, Path.Combine(singer.Location, "dsdur")); }
        catch (Exception e) { Log.Warning(e, "no dictionary of {Phonemizer} for {Singer}", type.Name, singer.Id); }
        kept[key] = (singer, g2p);
        return g2p;
    }

    static IG2p Load(Type type, string root)
    {
        var config = Yaml.DefaultDeserializer.Deserialize<DsConfig>(File.ReadAllText(Path.Combine(root, "dsconfig.yaml")));
        var phonemizer = PhonemizerFactory.Get(type)?.Create() ?? throw new InvalidOperationException("not a phonemizer");
        tokensField.SetValue(phonemizer, DiffSingerUtils.LoadPhonemes(Path.Combine(root, config.phonemes)));
        var g2p = (IG2p)loadMethod.Invoke(phonemizer, new object[] { root, config.use_lang_id })!;
        OwnCache(g2p);
        return g2p;
    }

    /// <summary>Give each word model in <paramref name="g2p"/> a cache of its own. The models of one language share a cache
    /// with no lock, which the thread of the phonemizers writes.</summary>
    static void OwnCache(IG2p g2p)
    {
        if (g2p is G2pPack) cacheProp.SetValue(g2p, new Dictionary<string, string[]>());
        foreach (var field in g2p.GetType().GetFields(Hidden))
            foreach (var inner in field.GetValue(g2p) switch { IG2p one => new[] { one }, IG2p[] many => many, _ => Array.Empty<IG2p>() })
                OwnCache(inner);
    }
}
