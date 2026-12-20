using System.Collections.Concurrent;
using OpenUtau.Api;
using OpenUtau.Core.Ustx;
using Log = Serilog.Log;

namespace PawUtau.Engine;

/// <summary>The phonemizer of a language that fits a voicebank best, found by a test: each phonemizer of the language
/// phonemizes a fixed text, and the one whose phonemes the voicebank has the most aliases for wins. The result is kept for
/// each voicebank and language, because a test loads the dictionaries of each phonemizer.</summary>
public static class PhonemizerProbe
{
    /// <summary>The winner of a test: the phonemizer, and of the phonemes it gave, how many the voicebank has.</summary>
    public sealed record Choice(PhonemizerFactory Factory, int Matched, int Total);

    /// <summary>The words that each English phonemizer phonemizes. They hold each vowel and most consonant clusters of
    /// English, so that a set of aliases that lacks a part of English gets fewer matches.</summary>
    static readonly string[] English =
    {
        "the", "quick", "brown", "fox", "jumps", "over", "lazy", "dog", "she", "sells", "sea", "shells", "by", "shore",
        "thank", "you", "very", "much", "love", "my", "heart", "light", "of", "night", "strong", "world", "play", "time",
    };

    /// <summary>The result of a test by voicebank id and language, with the singer object that it tested. A rescan of the
    /// voicebanks makes new singer objects, so an entry of an old object is tested again.</summary>
    static readonly ConcurrentDictionary<(string singer, string language), (USinger tested, Choice? choice)> Kept = new();

    /// <summary>The phonemizer of <paramref name="language"/> (OpenUtau's code, "EN") that fits <paramref name="singer"/>
    /// best, or null when the language has no test text or no phonemizer of it gives a phoneme the voicebank has.</summary>
    public static Choice? Best(USinger singer, string language, UProject project, UTrack track, Func<Type, bool> fits)
    {
        var key = (singer.Id, language);
        if (Kept.TryGetValue(key, out var kept) && ReferenceEquals(kept.tested, singer)) return kept.choice;
        var choice = Test(singer, language, project, track, fits);
        Kept[key] = (singer, choice);
        return choice;
    }

    /// <summary>Forget each result: the voicebank files changed (an install or a rescan).</summary>
    public static void Forget() => Kept.Clear();

    static Choice? Test(USinger singer, string language, UProject project, UTrack track, Func<Type, bool> fits)
    {
        if (language != "EN") return null;
        Choice? best = null;
        foreach (var factory in PhonemizerFactory.GetAll().Where(f => f.language == language && fits(f.type)))
        {
            var (matched, total) = Count(factory, singer, project, track);
            if (matched > 0 && (best == null || matched * best.Total > best.Matched * total))
                best = new Choice(factory, matched, total);
        }
        return best;
    }

    static (int matched, int total) Count(PhonemizerFactory factory, USinger singer, UProject project, UTrack track)
    {
        int matched = 0, total = 0;
        try
        {
            var phonemizer = factory.Create();
            phonemizer.SetSinger(singer);
            var groups = English.Select((word, i) => new[]
            {
                new Phonemizer.Note
                {
                    lyric = word, tone = 60, position = i * 480, duration = 480,
                    phonemeAttributes = Array.Empty<Phonemizer.PhonemeAttributes>(),
                },
            }).ToArray();
            phonemizer.SetTiming(project.timeAxis);
            phonemizer.SetUp(groups, project, track);
            for (int i = 0; i < groups.Length; i++)
            {
                Phonemizer.Note? prev = i > 0 ? groups[i - 1][0] : null;
                Phonemizer.Note? next = i + 1 < groups.Length ? groups[i + 1][0] : null;
                var result = phonemizer.Process(groups[i], prev, next, prev, next, i > 0 ? groups[i - 1] : Array.Empty<Phonemizer.Note>());
                foreach (var phoneme in result.phonemes ?? Array.Empty<Phonemizer.Phoneme>())
                {
                    total++;
                    if (singer.TryGetMappedOto(phoneme.phoneme, 60, out _)) matched++;
                }
            }
            phonemizer.CleanUp();
        }
        catch (Exception e)
        {
            Log.Debug("the test of the phonemizer {Name} failed: {Message}", factory.name, e.Message);
            return (0, 0);
        }
        return (matched, total);
    }
}
