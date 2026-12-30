using PawUtau.Engine;
using PawUtau.Protocol;

var failures = new List<string>();
void Check(bool ok, string what)
{
    if (!ok) failures.Add(what);
}

const string Lead = "lead";
const ulong Phrase = 0xA1;

{
    var renders = new RenderQueue<Job>();
    var job = new Job(Lead, Phrase, 2);
    renders.Add(job);
    Check(renders.Holds(Lead, Phrase, 2), "a render that waits holds its phrase");
    renders.CancelWaiting(j => j.TrackId == Lead);
    Check(!renders.Holds(Lead, Phrase, 2), "a render stopped while it waits gives its phrase back, so the phrase can render again");
    Check(renders.Waiting.Count == 0, "a render stopped while it waits leaves the queue");
}

{
    var renders = new RenderQueue<Job>();
    var job = new Job(Lead, Phrase, 2);
    renders.Add(job);
    renders.Start(0);
    Check(renders.Holds(Lead, Phrase, 2), "a render that runs holds its phrase");
    Check(!renders.Holds(Lead, Phrase, 1) && !renders.Holds("harmony", Phrase, 2) && !renders.Holds(Lead, 0xB2, 2),
        "a render holds only its own track, phrase and quality");
    renders.Finish(job, hasSound: true);
    Check(!renders.Holds(Lead, Phrase, 2), "a render that ended gives its phrase back");
}

foreach (var (what, stop, hasSound, end) in new (string, Action<Job>, bool, RenderEnd)[]
{
    ("with sound", _ => { }, true, RenderEnd.Sung),
    ("with no samples and no error", _ => { }, false, RenderEnd.Failed),
    ("with sound after it was stopped", j => j.Cancel(), true, RenderEnd.Dropped),
    ("with an error after it was stopped", j => j.Cancel(), false, RenderEnd.Dropped),
    ("with an error after a retake replaced it", j => j.Superseded = true, false, RenderEnd.Dropped),
})
{
    var renders = new RenderQueue<Job>();
    var job = new Job(Lead, Phrase, 2);
    renders.Add(job);
    renders.Start(0);
    stop(job);
    var got = renders.Finish(job, hasSound);
    Check(got == end, $"a render that ended {what} is {end}, not {got}");
    Check(!renders.Holds(Lead, Phrase, 2), $"a render that ended {what} gives its phrase back");
}

{
    var renders = new RenderQueue<Job>();
    var old = new Job(Lead, Phrase, 2);
    var other = new Job("harmony", Phrase, 2);
    renders.Add(old);
    renders.Add(other);
    renders.Start(0);
    renders.Cancel(j => j.TrackId == Lead);
    Check(old.Cancelled && !renders.Holds(Lead, Phrase, 2), "a render that runs with old settings does not hold its phrase from a new render");
    Check(renders.Holds("harmony", Phrase, 2), "and the renders of another track go on");
}

foreach (var (how, stop) in new (string, Action<Job>)[]
{
    ("stopped", j => j.Cancel()),
    ("replaced by a retake", j => j.Superseded = true),
})
{
    var renders = new RenderQueue<Job>();
    var job = new Job(Lead, Phrase, 2);
    renders.Add(job);
    renders.Start(0);
    stop(job);
    Check(!renders.Holds(Lead, Phrase, 2), $"a render that runs and is {how} gives its phrase back");
}

{
    ulong[] Keys(params ulong[] hashes) => PhraseKeys.Of(hashes);
    Check(Keys(0xA1, 0xB2).SequenceEqual(new ulong[] { 0xA1, 0xB2 }), "a phrase that comes once has its hash as its key");
    var song = Keys(0xA1, 0xB2, 0xA1, 0xA1, 0xB2);
    Check(song[0] == 0xA1 && song[1] == 0xB2 && song.Distinct().Count() == 5, "each place of a phrase that comes again has a key of its own");
    Check(Keys(0xA1, 0xA1, 0xB2)[1] == song[2], "the key of a place does not change with the other phrases");
}

foreach (var (what, cached, fresh, expected, renders, end) in new (string, float[]?, float[]?, bool, int, string)[]
{
    ("with sound in the cache", new[] { 0f, 0.5f }, new[] { 0.1f }, true, 1, "0.5"),
    ("with silence in the cache", new[] { 0f, 0f }, new[] { 0.1f }, true, 2, "0.1"),
    ("with noise that nobody hears in the cache", new[] { 0.00005f }, new[] { 0.1f }, true, 2, "0.1"),
    ("that is silent each time", new[] { 0f }, new[] { 0f }, true, 2, "SilentPhraseException"),
    ("that its curves make silent", new[] { 0f }, new[] { 0.1f }, false, 1, "0"),
    ("that was stopped", null, new[] { 0.1f }, true, 1, "nothing"),
    ("that throws after silence", new[] { 0f }, null, true, 2, "TimeoutException"),
})
{
    var cache = cached;
    int count = 0;
    bool empty = false;
    float[]? Render()
    {
        count++;
        return !empty ? cache : fresh ?? throw new TimeoutException();
    }
    string got;
    try { got = FreshRender.Samples(Render, expected, () => empty = true) is { } samples ? $"{samples.Max()}" : "nothing"; }
    catch (Exception e) { got = e.GetType().Name; }
    Check(got == end && count == renders, $"a phrase {what} gives {end} after {renders} renders, not {got} after {count}");
    Check(empty || got == "0.5" || got == "0" || got == "nothing", $"a phrase {what} empties its cache");
}

{
    bool empty = false;
    try { FreshRender.Samples(() => throw new TimeoutException(), true, () => empty = true); } catch (TimeoutException) { }
    Check(empty, "a phrase that fails empties its cache, so the next request renders it again");
}

foreach (var (what, volumes, dynamics, asks) in new (string, float[], float[]?, bool)[]
{
    ("with its normal volume and no dyn curve", new[] { 1f, 1f }, null, true),
    ("with its normal volume and dyn curve", new[] { 1f, 1f }, new[] { 1f, 1f, 1f, 1f, 1f }, true),
    ("with volume 0 on each phone", new[] { 0f, 0f }, null, false),
    ("with volume 0 on one phone", new[] { 0f, 1f }, null, true),
    ("with a dyn curve at its minimum", new[] { 1f, 1f }, new[] { 0f, 0f, 0f, 0f, 0f }, false),
    ("with a dyn curve at its minimum on one phone", new[] { 1f, 1f }, new[] { 1f, 0f, 0f, 0f, 0f }, true),
    ("with volume 0 on one phone and the dyn curve at its minimum on the other", new[] { 0f, 1f }, new[] { 1f, 0f, 0f, 0f, 0f }, false),
})
{
    var phones = volumes.Select((volume, i) => new PhoneVolume(i * 10, i * 10 + 10, volume));
    Check(PhraseVolume.AsksForSound(phones, dynamics) == asks, $"a phrase {what} asks for {(asks ? "sound" : "silence")}");
}

{
    using var renders = new ManualResetEventSlim();
    bool forgotten = false, underRender = false, ended = false;
    var other = new Thread(() => FreshRender.Shared(() =>
    {
        renders.Set();
        SpinWait.SpinUntil(() => Volatile.Read(ref forgotten) || Volatile.Read(ref ended) || FreshRender.Waiting > 0);
        underRender = forgotten;
        return 0;
    }));
    other.Start();
    renders.Wait();
    try { FreshRender.Samples(() => throw new TimeoutException(), true, () => Volatile.Write(ref forgotten, true)); } catch (TimeoutException) { }
    Volatile.Write(ref ended, true);
    other.Join();
    Check(forgotten && !underRender, "the cache of a phrase that fails is emptied only when no other phrase renders");
}

{
    const ulong Chorus = 0xC1, Verse = 0xD2;
    var sounds = new TrackSounds(maxSamples: 10);
    var chorus = new PhraseSound(new float[8], 1);
    var first = new Place(Chorus, Chorus, 4);
    var again = new Place(Chorus, 0xC2, 12);
    var verse = new Place(Verse, Verse, 20);
    sounds.Keep(Chorus, chorus);
    sounds.Sent(first);
    sounds.Sent(again);
    Check(sounds.Needs(first) == Supply.Nothing, "a place whose sound was sent needs nothing");
    Check(sounds.Needs(first with { StartSec = 5 }) == Supply.Send, "a place that moved gets its sound from the cache");
    sounds.Keep(Verse, new PhraseSound(new float[8], 1));
    sounds.Sent(verse);
    Check(sounds.Of(Chorus) == null && sounds.Of(Verse) != null, "the oldest sound goes when the cache is full");
    Check(sounds.Needs(again) == Supply.Nothing && sounds.StateOf(again) == PhraseStateKind.Final,
        "a place that the extension has does not render again when its sound goes from the cache");

    var alone = again with { Key = PhraseKeys.Of(new[] { Chorus, Verse })[0] };
    Check(sounds.Needs(alone) == Supply.Render, "a place that takes the key of a place that went renders again when its sound is not in the cache");
    Check(sounds.StateOf(alone) != PhraseStateKind.Final, "a place is not final before its sound is sent");
    sounds.Keep(Chorus, chorus);
    Check(sounds.Needs(alone) == Supply.Send && sounds.StateOf(alone) != PhraseStateKind.Final, "nor when its sound is only in the cache");
    sounds.Sent(alone);
    Check(sounds.Needs(alone) == Supply.Nothing && sounds.StateOf(alone) == PhraseStateKind.Final, "a place whose sound was sent is final");
    sounds.Lay(new[] { Verse });
    Check(sounds.Needs(alone) == Supply.Send, "a place that left the layout and came back gets its sound again");
}

{
    var model = new SungTones(new[] { 0f, 1000f }, new[] { 69f, 69f }, null);
    var written = Enumerable.Repeat(6900f, 201).ToArray();
    var notes = new[] { new NoteVibrato(480, 480, at => at < 0.5f ? 0 : 60) };
    var vibrato = PitchCurve.Vibrato(first: 480, points: 201, notes);
    var sung = PitchCurve.Over(model, written, leading: 0, vibrato);
    Check(sung[20] == 6900 && sung[60] == 6960 && sung[120] == 6900,
        $"the vibrato of a note is sung over the pitch model, on its note only, not {sung[20]}, {sung[60]}, {sung[120]}");
    Check(PitchCurve.Vibrato(960, 40, notes) == null, "a phrase whose notes have no vibrato gets none");
    var drawn = PitchCurve.Difference(written.Select(c => c + 10).ToArray(), written);
    Check(PitchCurve.Over(model, written, 0, drawn, vibrato)[60] == 6970, "the drawn pitch adds to the vibrato");
    var breath = new SungTones(new[] { 0f, 100f, 1000f }, new[] { 60f, 60f, 60f }, new[] { false, true, true });
    Check(PitchCurve.Over(breath, written, 0, vibrato)[0] == 6900, "where the model sings no pitch, the note gives it");
}

{
    Func<string, string> With(string name, string value) => option => option == name ? value : "";
    string plain = SoundOptions.Key(_ => "");
    foreach (var (name, value, again) in new[]
    {
        ("pitchmode", "manual", true), ("pitchshift", "20", true), ("unison", "4", true), ("unison_pitch", "8", true),
        ("language", "en", false),
    })
        Check(SoundOptions.Key(With(name, value)) != plain == again, $"a change of {name} {(again ? "sings the track again" : "keeps its sound")}");
}

{
    var dictionary = new Dictionary<string, string[]>
    {
        ["uno"] = new[] { "u", "n", "o" }, ["ad"] = new[] { "a", "d" }, ["amore"] = new[] { "a", "m", "o", "r", "e" },
        ["aiuto"] = new[] { "a", "i", "u", "t", "o" }, ["love"] = new[] { "l", "a", "v" }, ["sempre"] = new[] { "s", "e", "m", "p", "r", "e" },
    };
    foreach (var (what, pieces, expected) in new (string, WordPiece[], string)[]
    {
        ("u- of uno", new[] { new WordPiece(1, new[] { "u", "no" }) }, "u"),
        ("no_ad", new[] { new WordPiece(2, new[] { "u", "no" }), new WordPiece(1, new[] { "ad" }) }, "n o a d"),
        ("no_a- of amore", new[] { new WordPiece(2, new[] { "u", "no" }), new WordPiece(1, new[] { "a", "mo", "re" }) }, "n o a"),
        ("iu of aiuto", new[] { new WordPiece(2, new[] { "a", "iu", "to" }) }, "i u"),
        ("pre of sempre", new[] { new WordPiece(2, new[] { "sem", "pre" }) }, "m p r e"),
        ("ve of love", new[] { new WordPiece(2, new[] { "lo", "ve" }) }, "v"),
        ("a word with no phonemes", new[] { new WordPiece(1, new[] { "xyz" }) }, "nothing"),
    })
    {
        var got = WordPhonemes.Of(pieces, dictionary.GetValueOrDefault, p => "aeiou".Contains(p));
        Check((got == null ? "nothing" : string.Join(' ', got)) == expected, $"{what} sings {expected}, not {string.Join(' ', got ?? new[] { "nothing" })}");
    }
}

foreach (var failure in failures) Console.Error.WriteLine($"FAIL: {failure}");
Console.WriteLine(failures.Count == 0 ? "engine: all checks pass" : $"engine: {failures.Count} checks fail");
return failures.Count == 0 ? 0 : 1;

sealed record Place(ulong Hash, ulong Key, double StartSec) : IPhrasePlace;

sealed class Job(string trackId, ulong hash, byte quality) : IQueuedRender
{
    public string TrackId { get; } = trackId;
    public ulong Hash { get; } = hash;
    public byte Quality { get; } = quality;
    public bool Cancelled { get; private set; }
    public bool Superseded { get; set; }
    public void Cancel() => Cancelled = true;
}
