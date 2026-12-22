namespace PawUtau.Engine;

/// <summary>A render of one phrase of a track at one quality, as <see cref="RenderQueue{TJob}"/> keeps it.</summary>
public interface IQueuedRender
{
    string TrackId { get; }
    ulong Hash { get; }
    byte Quality { get; }
    /// <summary>The render is stopped: it does not run, and a render that runs drops its result.</summary>
    bool Cancelled { get; }
    /// <summary>A newer render of the same phrase replaced this one (a retake).</summary>
    bool Superseded { get; }
    void Cancel();
}

/// <summary>What the end of a render means for its phrase.</summary>
public enum RenderEnd
{
    /// <summary>The render was stopped or replaced: its result and its failure count for nothing.</summary>
    Dropped,
    /// <summary>The render ended with no sound: the phrase has an error.</summary>
    Failed,
    /// <summary>The render made the sound of the phrase.</summary>
    Sung,
}

/// <summary>
/// The renders that wait and the renders that run. A phrase of a track has at most one render of each quality that is
/// not stopped, and these two lists are the only record of it: a render that is stopped while it waits gives its place
/// back at once, and the phrase can render when it is wanted again. The caller holds the lock of the scheduler.
/// </summary>
public sealed class RenderQueue<TJob> where TJob : class, IQueuedRender
{
    readonly List<TJob> waiting = new();
    readonly HashSet<TJob> running = new(ReferenceEqualityComparer.Instance);

    /// <summary>The renders that wait, in the order they came.</summary>
    public IReadOnlyList<TJob> Waiting => waiting;

    /// <summary>The renders that wait and the renders that run.</summary>
    public IEnumerable<TJob> All => waiting.Concat(running);

    /// <summary>Whether a render of the phrase <paramref name="hash"/> of the track at <paramref name="quality"/> waits or
    /// runs, and is not stopped or replaced.</summary>
    public bool Holds(string trackId, ulong hash, byte quality) =>
        All.Any(j => !j.Cancelled && !j.Superseded && j.TrackId == trackId && j.Hash == hash && j.Quality == quality);

    public void Add(TJob job) => waiting.Add(job);

    /// <summary>Stop each render that waits and that <paramref name="which"/> chooses, and take it out.</summary>
    public void CancelWaiting(Func<TJob, bool> which)
    {
        foreach (var job in waiting.Where(which)) job.Cancel();
        DropCancelled();
    }

    /// <summary>Stop each render that <paramref name="which"/> chooses, also one that runs: what it renders is old, and it
    /// must not hold its phrase from a new render.</summary>
    public void Cancel(Func<TJob, bool> which)
    {
        foreach (var job in All.Where(which)) job.Cancel();
        DropCancelled();
    }

    /// <summary>Take out each render that waits and was stopped.</summary>
    public void DropCancelled() => waiting.RemoveAll(j => j.Cancelled);

    /// <summary>The render that waits at <paramref name="index"/> runs now.</summary>
    public TJob Start(int index)
    {
        var job = waiting[index];
        waiting.RemoveAt(index);
        running.Add(job);
        return job;
    }

    /// <summary>The render ended and gives its phrase back. <paramref name="hasSound"/> is false when it failed, and also
    /// when the renderer gave no samples and no error. The caller acts on the answer under the same lock.</summary>
    public RenderEnd Finish(TJob job, bool hasSound)
    {
        running.Remove(job);
        if (job.Cancelled || job.Superseded) return RenderEnd.Dropped;
        return hasSound ? RenderEnd.Sung : RenderEnd.Failed;
    }
}
