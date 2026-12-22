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

foreach (var failure in failures) Console.Error.WriteLine($"FAIL: {failure}");
Console.WriteLine(failures.Count == 0 ? "render queue: all checks pass" : $"render queue: {failures.Count} checks fail");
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
