using PawUtau.Engine;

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

foreach (var failure in failures) Console.Error.WriteLine($"FAIL: {failure}");
Console.WriteLine(failures.Count == 0 ? "engine: all checks pass" : $"engine: {failures.Count} checks fail");
return failures.Count == 0 ? 0 : 1;

sealed class Job(string trackId, ulong hash, byte quality) : IQueuedRender
{
    public string TrackId { get; } = trackId;
    public ulong Hash { get; } = hash;
    public byte Quality { get; } = quality;
    public bool Cancelled { get; private set; }
    public bool Superseded { get; set; }
    public void Cancel() => Cancelled = true;
}
