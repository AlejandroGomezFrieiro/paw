using OpenUtau.Api;
using OpenUtau.Core;
using OpenUtau.Core.Render;
using OpenUtau.Core.Ustx;
using OpenUtau.Core.Util;
using PawUtau.Protocol;
using Log = Serilog.Log;
using ProtoPhraseLayout = PawUtau.Protocol.PhraseLayout;
using RenderProgress = OpenUtau.Core.Render.Progress;

namespace PawUtau.Engine;

/// <summary>
/// Renders OpenUtau phrases one at a time and pushes them to the extension as PhraseAudio frames.
///
/// Placement : a phrase's audio starts at <see cref="RenderPhrase.Layout"/>.StartMs, i.e.
/// <c>renderer.Layout(phrase).positionMs - leadingMs</c> -- the slot offset RenderEngine itself uses when mixing, so
/// sample 0 sits before the first note by the renderer's leading pre-utterance (preutterance for classic, the model head
/// for DiffSinger). The first sample is therefore heard exactly where paw plays the note.
///
/// Audio is cached per (trackId, RenderPhrase.hash). The hash is a content hash (singer, renderer, wavtool, phonemes,
/// curves, tempo-map stamp), so an unchanged phrase is never re-rendered and survives a move in time (only startSec changes).
///
/// The hash of the content is the key of a render, of its audio and of its state. The key of a phrase on the wire is
/// <see cref="PhraseKeys"/>: a phrase that comes again in the track renders once and is sent for each place.
///
/// PhraseLayout is sent before any PhraseAudio of a new hash and on every state change. While a part is being
/// re-phonemized its previous entries stay in the layout as placeholders (state Rendering), which is what lets the
/// extension keep the old clip audible (stale-while-revalidate).
/// </summary>
public sealed class RenderScheduler : IDisposable
{
    const uint SampleRate = 44100;
    const int TickStep = Proto.CurveGridTicks;
    const long MaxCachedSamples = 40L * 1024 * 1024;   // ~15 min of mono f32; LRU beyond that

    sealed class CachedAudio
    {
        public float[] Samples = Array.Empty<float>();
        public byte Channels = 1;               // 2 = interleaved stereo (unison)
    }

    sealed class PhraseEntry
    {
        public string PartId = "";
        /// <summary>The hash of the content: phrases with the same hash sound the same.</summary>
        public ulong Hash;
        /// <summary>The key of this place of the content on the wire, unique in the track.</summary>
        public ulong Key;
        public double StartSec, EndSec;
        public RenderPhrase Phrase = null!;
        public UVoicePart Part = null!;
    }

    sealed class PartRuntime
    {
        public string PartId = "";
        public UVoicePart? Part;
        public List<PhraseEntry> Entries = new();
        public bool Waiting;      // phonemization / phrase build in flight: keep the old entries as placeholders
        public long Token;
    }

    sealed class TrackRuntime
    {
        public string Id = "";
        public readonly Dictionary<string, PartRuntime> Parts = new();
        public readonly Dictionary<ulong, CachedAudio> Cache = new();
        public readonly Dictionary<ulong, byte> States = new();   // hash -> PhraseStateKind
        /// <summary>Where the extension has the final audio of each phrase: the start in seconds by the key of the phrase.</summary>
        public readonly Dictionary<ulong, double> Sent = new();
        /// <summary>Every phrase of the track in the order of the song.</summary>
        public IEnumerable<PhraseEntry> Entries => Parts.Values.SelectMany(p => p.Entries).OrderBy(e => e.StartSec);
        public ulong Seq;
        /// <summary>No PhraseLayout has been sent for this track yet (new connection / new track). Keeps old clips alive
        /// across an engine restart until the first real phrase list is known (protocol section 7.2, rule 4).</summary>
        public bool Quiet = true;
    }

    sealed class RenderJob : IQueuedRender
    {
        public string TrackId = "";
        public string PartId = "";
        public ulong Hash;
        public UVoicePart Part = null!;
        public RenderPhrase Phrase = null!;
        public double StartSec, EndSec;
        public byte Quality = PawUtau.Protocol.Quality.Final;
        public ulong Seq;
        /// <summary>DiffSinger job: OpenUtau serializes DiffSinger renders behind a static lock, so at most one runs.</summary>
        public bool IsDs;
        public readonly CancellationTokenSource Cts = new();
        public readonly DateTime Created = DateTime.UtcNow;
        public volatile bool Cancelled;
        /// <summary>Replaced by a newer job for the same hash (a retake): its place in the queue belongs to the new job.</summary>
        public bool Superseded;

        string IQueuedRender.TrackId => TrackId;
        ulong IQueuedRender.Hash => Hash;
        byte IQueuedRender.Quality => Quality;
        bool IQueuedRender.Cancelled => Cancelled;
        bool IQueuedRender.Superseded => Superseded;

        public void Cancel()
        {
            Cancelled = true;
            try { Cts.Cancel(); } catch (ObjectDisposedException) { }
        }

        public double Distance(double playheadSec)
        {
            if (playheadSec >= StartSec && playheadSec <= EndSec) return 0;
            return Math.Min(Math.Abs(StartSec - playheadSec), Math.Abs(EndSec - playheadSec));
        }
    }

    readonly IEngineConnection conn;
    readonly object gate = new();
    readonly Dictionary<string, TrackRuntime> tracks = new();
    readonly RenderQueue<RenderJob> renders = new();
    readonly List<Thread> workers = new();
    /// <summary>DiffSinger jobs being rendered (0 or 1). Only one is let through: OpenUtau's DiffSinger renderer holds a static
    /// lock anyway, a second one would just park a worker that classic phrases or other tracks could use, and the
    /// temporary DiffSinger step override in Preferences must not be changed under a running render.</summary>
    int dsInFlight;
    readonly HashSet<UVoicePart> waitingParts = new(ReferenceEqualityComparer.Instance);

    volatile bool stopping;
    SetRenderPolicy policy = new();
    volatile bool playing;
    double playheadSec;
    double editCursorSec;

    /// <summary>Per track: render with the renderer's AI pitch as the base (set by the session from the track config).</summary>
    public Func<string, bool>? AiPitchFor;
    /// <summary>Per track: unison settings (null = one voice).</summary>
    public Func<string, UnisonSettings?>? UnisonFor;
    /// <summary>Per track: pitch shift in cents added to the sung pitch (track option pitchshift).</summary>
    public Func<string, int>? PitchShiftFor;
    /// <summary>The id of a note of a part by its index in the notes of the part (on the pump: the mirror is not thread
    /// safe), or 0.</summary>
    public Func<string, UVoicePart, int, uint>? NoteIdFor;

    public RenderScheduler(IEngineConnection conn)
    {
        this.conn = conn;
        for (int i = 0; i < WorkerCount; i++)
        {
            var t = new Thread(WorkerLoop) { IsBackground = true, Name = $"paw-utau-render-{i}" };
            workers.Add(t);
            t.Start();
        }
    }

    /// <summary>Render workers: PAW_UTAU_RENDER_WORKERS, else 2..4 by core count. One may run DiffSinger, the others take
    /// classic phrases and other tracks so they never queue behind a multi-second DiffSinger render.</summary>
    public static int WorkerCount
    {
        get
        {
            if (int.TryParse(Environment.GetEnvironmentVariable("PAW_UTAU_RENDER_WORKERS"), out var n) && n > 0) return Math.Min(n, 16);
            return Math.Clamp(Environment.ProcessorCount / 4, 2, 4);
        }
    }

    // ---- policy / transport -----------------------------------------------------------------------------------------------
    public SetRenderPolicy Policy
    {
        get { lock (gate) return policy; }
        set { lock (gate) policy = value; }
    }

    public void SetTransport(Transport t)
    {
        playing = t.Playing;
        playheadSec = t.PosSec;
        editCursorSec = t.EditCursorSec;
    }

    /// <summary>Full SyncProject / new connection: the logical layout restarts, the cache is dropped.</summary>
    public void Reset(ulong seq)
    {
        lock (gate)
        {
            renders.Cancel(_ => true);
            tracks.Clear();
            waitingParts.Clear();
            Monitor.PulseAll(gate);
        }
    }

    public bool IsWaiting(UVoicePart part) { lock (gate) return waitingParts.Contains(part); }

    // ---- inputs from the session (pump thread) ----------------------------------------------------------------------------
    /// <summary>The part changed and needs a phrase build once phonemization is done. Old entries stay as placeholders.</summary>
    public void MarkPartWaiting(string trackId, string partId, UVoicePart part, ulong seq)
    {
        lock (gate)
        {
            var tr = Track(trackId, seq);
            var pr = Part(tr, partId);
            pr.Token++;
            pr.Waiting = true;
            pr.Part = part;
            waitingParts.Add(part);
            PublishLayout(tr);
        }
    }

    /// <summary>Phonemes for the part are up to date: snapshot the phrases off the pump and render what is new.</summary>
    public void SchedulePart(string trackId, string partId, UVoicePart part, ulong seq)
    {
        long token;
        lock (gate)
        {
            var tr = Track(trackId, seq);
            var pr = Part(tr, partId);
            token = ++pr.Token;
            pr.Part = part;
            pr.Waiting = false;
            tr.Seq = seq;
            waitingParts.Remove(part);
            renders.CancelWaiting(job => job.TrackId == trackId && job.PartId == partId && !JobStillWanted(tr, job));
            Monitor.PulseAll(gate);
        }
        Task.Run(() =>
        {
            // Blocks this pool thread, never the pump: the phrase builder posts its result to the pump.
            if (!OuInternals.WaitPhraseSource(part, TimeSpan.FromSeconds(30)))
                Log.Warning("phrase build for part {Part} did not finish in time", partId);
            ApplyPartPhrases(trackId, partId, token, part, OuInternals.PhrasesOf(part), seq);
        });
    }

    public void RemovePart(string partId)
    {
        lock (gate)
        {
            foreach (var tr in tracks.Values)
            {
                if (!tr.Parts.Remove(partId)) continue;
                renders.CancelWaiting(job => job.PartId == partId && !JobStillWanted(tr, job));
                PlacePhrases(tr);
                PublishLayout(tr);
            }
        }
    }

    public void RemoveTrack(string trackId)
    {
        lock (gate)
        {
            if (!tracks.Remove(trackId, out var tr)) return;
            renders.Cancel(job => job.TrackId == trackId);
            _ = tr;
        }
    }

    /// <summary>
    /// Drop cached audio for a track (track config change / Invalidate) and keep the previous phrases in the layout as
    /// Pending placeholders until the caller replaces them with a new phrase snapshot. This is the stale-while-revalidate
    /// path: old clips stay audible while the new renderer/singer works.
    /// </summary>
    public void InvalidateTrack(string trackId)
    {
        lock (gate)
        {
            if (!tracks.TryGetValue(trackId, out var tr)) return;
            tr.Cache.Clear();
            tr.States.Clear();
            tr.Sent.Clear();
            renders.Cancel(job => job.TrackId == trackId);
            foreach (var pr in tr.Parts.Values) { pr.Waiting = true; pr.Token++; }
            PublishLayout(tr);
        }
    }

    /// <summary>Invalidate one part: forget its phrases and its cached audio, re-render once the caller re-phonemizes.</summary>
    /// <summary>The phrases of a part as currently scheduled: (scheduler hash, phrase).</summary>
    public List<(ulong Hash, RenderPhrase Phrase)> PhrasesOf(string trackId, string partId)
    {
        lock (gate)
        {
            if (!tracks.TryGetValue(trackId, out var tr) || !tr.Parts.TryGetValue(partId, out var pr)) return new();
            return pr.Entries.Select(e => (e.Hash, e.Phrase)).ToList();
        }
    }

    /// <summary>
    /// Render these phrases again although their content hash is unchanged (an AI pitch retake / take change): drop
    /// their audio, cancel queued and running renders (a running one would bring back the old take) and enqueue them.
    /// </summary>
    public void InvalidatePhrases(string trackId, IReadOnlyCollection<ulong> hashes)
    {
        lock (gate)
        {
            if (!tracks.TryGetValue(trackId, out var tr)) return;
            var set = new HashSet<ulong>(hashes);
            foreach (var job in renders.All.Where(job => job.TrackId == trackId && set.Contains(job.Hash)))
            {
                job.Cancel();
                job.Superseded = true;
            }
            renders.DropCancelled();
            foreach (var h in set)
            {
                tr.Cache.Remove(h);
                tr.States[h] = PhraseStateKind.Pending;
            }
            foreach (var e in tr.Entries.Where(e => set.Contains(e.Hash)).ToArray())
            {
                tr.Sent.Remove(e.Key);
                EnsureAudio(tr, e);
            }
            PublishLayout(tr);
        }
    }

    public void InvalidatePart(string trackId, string partId)
    {
        lock (gate)
        {
            if (!tracks.TryGetValue(trackId, out var tr) || !tr.Parts.TryGetValue(partId, out var pr)) return;
            foreach (var e in pr.Entries) tr.Cache.Remove(e.Hash);
            pr.Entries.Clear();
            PlacePhrases(tr);
            pr.Waiting = true;
            pr.Token++;
            renders.Cancel(job => job.TrackId == trackId && job.PartId == partId);
            PublishLayout(tr);
        }
    }

    /// <summary>Tempo map changed: every start time and phrase hash changed. Keep the old entries as placeholders, drop audio.</summary>
    public void InvalidateAllCaches()
    {
        lock (gate)
        {
            foreach (var tr in tracks.Values)
            {
                tr.Cache.Clear();
                tr.States.Clear();
                tr.Sent.Clear();
                renders.Cancel(job => job.TrackId == tr.Id);
                foreach (var pr in tr.Parts.Values) { pr.Waiting = true; pr.Token++; }
                PublishLayout(tr);
            }
        }
    }

    // ---- phrase snapshots --------------------------------------------------------------------------------------------------
    void ApplyPartPhrases(string trackId, string partId, long token, UVoicePart part, RenderPhrase[] phrases, ulong seq)
    {
        var now = new List<PhraseEntry>(phrases.Length);
        foreach (var p in phrases)
            now.Add(new PhraseEntry
            {
                PartId = partId, Hash = p.hash, StartSec = p.Layout.StartMs / 1000.0, EndSec = p.Layout.EndMs / 1000.0,
                Phrase = p, Part = part,
            });

        lock (gate)
        {
            if (!tracks.TryGetValue(trackId, out var tr)) return;
            if (!tr.Parts.TryGetValue(partId, out var pr) || pr.Token != token) return;   // superseded
            pr.Entries = now;
            pr.Waiting = false;
            pr.Part = part;
            tr.Seq = seq;
            waitingParts.Remove(part);
            renders.CancelWaiting(job => job.TrackId == trackId && job.PartId == partId && !JobStillWanted(tr, job));
            PlacePhrases(tr);
            foreach (var e in now) EnsureAudio(tr, e);
            PublishLayout(tr, hasPhrases: true);
            Monitor.PulseAll(gate);
        }
    }

    /// <summary>Give each phrase of a track its key, after its phrases changed. A phrase that comes again can take the key of
    /// a place that went, so the audio that the cache holds goes to each place that the extension does not have.</summary>
    void PlacePhrases(TrackRuntime tr)
    {
        var entries = tr.Entries.ToArray();
        var keys = PhraseKeys.Of(entries.Select(e => e.Hash).ToArray());
        for (int i = 0; i < entries.Length; i++) entries[i].Key = keys[i];
        foreach (var e in entries)
            if (tr.Cache.ContainsKey(e.Hash)) EnsureAudio(tr, e);
    }

    /// <summary>Send again the audio of the phrases of a track with these keys, which the extension does not have: from the
    /// cache when it holds them, else by a new render. A phrase that is not in the layout of the track is skipped.</summary>
    public void SendAgain(string trackId, IReadOnlyCollection<ulong> keys)
    {
        lock (gate)
        {
            if (!tracks.TryGetValue(trackId, out var tr)) return;
            var set = new HashSet<ulong>(keys);
            foreach (var e in tr.Entries.Where(e => set.Contains(e.Key)).ToArray())
            {
                tr.Sent.Remove(e.Key);
                EnsureAudio(tr, e);
            }
            Monitor.PulseAll(gate);
        }
    }

    /// <summary>Sends the cached audio of an entry (a phrase that only moved), otherwise queues a render.</summary>
    void EnsureAudio(TrackRuntime tr, PhraseEntry e)
    {
        if (tr.Cache.TryGetValue(e.Hash, out var cached) && cached.Samples.Length > 0)
        {
            if (tr.Sent.TryGetValue(e.Key, out var at) && Math.Abs(at - e.StartSec) < 1e-6) return;
            tr.Sent[e.Key] = e.StartSec;
            tr.States[e.Hash] = PhraseStateKind.Final;
            SendAudio(tr, e, cached.Samples, Quality.Final, tr.Seq, cached.Channels);
            return;
        }
        if (renders.Holds(tr.Id, e.Hash, Quality.Final) || renders.Holds(tr.Id, e.Hash, Quality.Draft)) return;
        // Fast draft for DiffSinger: every phrase without audio is "the first render after an edit" (or is needed while playing),
        // so draft first whenever the policy enables it; the final pass follows after finalDelayMs of idle time.
        bool draft = policy.DraftWhilePlaying && policy.DsDraftSteps > 0
            && OuInternals.RendererOf(e.Phrase).SingerType == USingerType.DiffSinger;
        Enqueue(tr, e, draft ? Quality.Draft : Quality.Final);
    }

    void Enqueue(TrackRuntime tr, PhraseEntry e, byte quality, bool force = false)
    {
        if (stopping) return;
        if (!force && renders.Holds(tr.Id, e.Hash, quality)) return;
        var job = new RenderJob
        {
            TrackId = tr.Id, PartId = e.PartId, Hash = e.Hash, Part = e.Part, Phrase = e.Phrase,
            StartSec = e.StartSec, EndSec = e.EndSec, Quality = quality, Seq = tr.Seq,
            IsDs = OuInternals.RendererOf(e.Phrase).SingerType == USingerType.DiffSinger,
        };
        bool hadDraft = tr.States.TryGetValue(e.Hash, out var st) && st == PhraseStateKind.Draft;
        if (!(quality == Quality.Final && hadDraft)) tr.States[e.Hash] = PhraseStateKind.Pending;
        renders.Add(job);
        PublishLayout(tr);
        Monitor.PulseAll(gate);
    }

    static bool JobStillWanted(TrackRuntime tr, RenderJob job) =>
        tr.Parts.Values.Any(p => p.Entries.Any(e => e.Hash == job.Hash));

    // ---- worker ------------------------------------------------------------------------------------------------------------
    void WorkerLoop()
    {
        while (true)
        {
            RenderJob? job = null;
            lock (gate)
            {
                if (stopping) return;
                renders.DropCancelled();
                var queue = renders.Waiting;
                if (queue.Count == 0) { Monitor.Wait(gate, 100); continue; }
                double head = playing ? playheadSec : editCursorSec;
                double best = double.MaxValue;
                int bestAt = -1;
                for (int i = 0; i < queue.Count; i++)
                {
                    var j = queue[i];
                    if (tracks.TryGetValue(j.TrackId, out var trj) && j.Seq < trj.Seq) j.Seq = trj.Seq;   // newer state, same content
                    if (j.IsDs && dsInFlight > 0) continue;   // leave it for the worker that finishes the running DiffSinger job
                    double d = j.Distance(head);
                    if (d < best) { best = d; bestAt = i; }
                }
                if (bestAt < 0) { Monitor.Wait(gate, 100); continue; }
                job = renders.Start(bestAt);
                if (job.IsDs) dsInFlight++;
                if (tracks.TryGetValue(job.TrackId, out var tr) &&
                    (!tr.States.TryGetValue(job.Hash, out var st) || st != PhraseStateKind.Draft))
                {
                    tr.States[job.Hash] = PhraseStateKind.Rendering;
                    PublishLayout(tr);
                }
            }
            RenderOne(job);
        }
    }

    /// <summary>What a render made: the samples and their channels, and the phrase as it was sung (with its pitch).</summary>
    sealed record Sung(float[] Samples, byte Channels, RenderPhrase Phrase);

    void RenderOne(RenderJob job)
    {
        Sung? sung = null;
        Exception? failure = null;
        try { sung = Render(job); }
        catch (Exception e) { failure = e; }

        RenderEnd end;
        var places = Array.Empty<PhraseEntry>();
        lock (gate)
        {
            end = renders.Finish(job, hasSound: sung != null);
            if (job.IsDs) dsInFlight--;
            Monitor.PulseAll(gate);
            if (end != RenderEnd.Dropped && (places = Land(job, sung)).Length == 0) end = RenderEnd.Dropped;
        }
        job.Cts.Dispose();

        if (end == RenderEnd.Failed) TellFailure(job, places, failure ?? new InvalidOperationException("the renderer gave no sound"));
        else if (end == RenderEnd.Sung && job.Quality == Quality.Final)
            foreach (var place in places) SendSungPitch(place, job.Seq, sung!.Phrase);
    }

    /// <summary>Render a phrase on this worker. Null when the renderer gave no samples, or the job was stopped.</summary>
    Sung? Render(RenderJob job)
    {
        var cts = job.Cts;
        var renderer = OuInternals.RendererOf(job.Phrase);
        bool isDs = renderer.SingerType == USingerType.DiffSinger;
        int steps;
        lock (gate) steps = job.Quality == Quality.Draft ? policy.DsDraftSteps : policy.DsFinalSteps;

        var progress = new RenderProgress(Math.Max(1, job.Phrase.phones.Length));
        // SynthV-style automatic pitch (track option pitchmode, on by default for renderers with a pitch model)
        var sw = System.Diagnostics.Stopwatch.StartNew();
        bool ai = AiPitchFor?.Invoke(job.TrackId) ?? false;
        int shift = PitchShiftFor?.Invoke(job.TrackId) ?? 0;
        var phrase = AiPitch.Shifted(AiPitch.WithTimbre(job.Phrase, ai ? AiPitch.Apply(renderer, job.Phrase) : job.Phrase), shift);
        long aiMs = sw.ElapsedMilliseconds;
        bool audible = phrase.dynamics == null || !FreshRender.IsSilent(phrase.dynamics);
        var samples = FreshRender.Samples(
            () =>
            {
                var made = RenderWith(renderer, phrase, job, progress, isDs && steps > 0 ? steps : 0, cts)?.samples;
                return job.Cancelled || made == null || made.Length == 0 ? null : made;
            },
            audible, phrase.DeleteCacheFiles);
        Log.Information("timing phrase {Hash:x16} q={Quality} phones={Phones} ai={Ai}ms render={Render}ms queued={Queued}ms",
            job.Hash, job.Quality, job.Phrase.phones.Length, aiMs, sw.ElapsedMilliseconds - aiMs,
            (long)(DateTime.UtcNow - job.Created).TotalMilliseconds - sw.ElapsedMilliseconds);
        if (job.Cancelled || samples == null) return null;

        // unison: the final pass adds the doubles (drafts stay the lead alone, so edits answer quickly)
        var uni = UnisonFor?.Invoke(job.TrackId);
        if (uni == null || job.Quality != Quality.Final) return new Sung(samples, 1, phrase);
        var swU = System.Diagnostics.Stopwatch.StartNew();
        var mixed = Unison.Mix(uni, samples, (int)SampleRate,
            v => AiPitch.Detuned(AiPitch.Shifted(AiPitch.WithTimbre(job.Phrase, ai ? AiPitch.Apply(renderer, job.Phrase, v) : job.Phrase), shift), Unison.Voice(uni, v).Cents, v),
            p => RenderWith(renderer, p, job, progress, isDs && steps > 0 ? steps : 0, cts)?.samples,
            () => job.Cancelled || cts.IsCancellationRequested);
        if (mixed == null) return null;
        Log.Information("unison phrase {Hash:x16}: {Voices} voices in {Ms} ms", job.Hash, uni.Voices, swU.ElapsedMilliseconds);
        return new Sung(mixed, 2, phrase);
    }

    /// <summary>Put the end of a render in its track: its sound, or the error of its phrase when <paramref name="sung"/> is
    /// null. Gives each place of the phrase in the song, none when it is not there any more. The caller holds the
    /// lock.</summary>
    PhraseEntry[] Land(RenderJob job, Sung? sung)
    {
        if (!tracks.TryGetValue(job.TrackId, out var tr)) return Array.Empty<PhraseEntry>();
        // The part may have moved while this phrase rendered; the hash says the content is unchanged, so take
        // the current placement (startSec = project time of sample 0, from the phrase's Layout).
        var places = tr.Entries.Where(x => x.Hash == job.Hash).ToArray();
        if (places.Length == 0) return places;
        if (sung == null)
        {
            tr.States[job.Hash] = PhraseStateKind.Error;
            PublishLayout(tr);
            return places;
        }
        if (job.Quality == Quality.Final)
        {
            tr.Cache[job.Hash] = new CachedAudio { Samples = sung.Samples, Channels = sung.Channels };
            foreach (var place in places) tr.Sent[place.Key] = place.StartSec;
            tr.States[job.Hash] = PhraseStateKind.Final;
            TrimCache(tr);
        }
        else tr.States[job.Hash] = PhraseStateKind.Draft;
        foreach (var place in places) SendAudio(tr, place, sung.Samples, job.Quality, tr.Seq, sung.Channels);
        PublishLayout(tr);
        // DiffSinger draft-then-final: the draft frame is already audible, queue the final pass now.
        if (job.Quality == Quality.Draft) Enqueue(tr, places[0], Quality.Final, force: true);
        return places;
    }

    /// <summary>Tell the extension of each place of a phrase that did not render, and the log once.</summary>
    void TellFailure(RenderJob job, PhraseEntry[] places, Exception e)
    {
        Log.Error(e, "render failed for phrase {Hash:x16}", job.Hash);
        // the classic renderers without libworldline and without a resampler: say what to do, not "cannot load worldline"
        string why = !Bootstrap.WorldlineAvailable && MissesWorldline(e) && OuInternals.RendererOf(job.Phrase).SingerType == USingerType.Classic
            ? Bootstrap.NoResamplerMessage : e.Message;
        foreach (var place in places) conn.Send(RenderFailure(job, place, e, why));
        conn.Send(new PawUtau.Protocol.Log { Level = LogLevel.Error, Source = "render", Message = $"phrase {job.Hash:x16}: {why}" });
    }

    /// <summary>The error of a phrase that did not render: where the phrase is, and the note, the lyric and the alias of a
    /// phone. For a failed request of a phone (a <see cref="SynthRequestError"/>) the phone is that one, with the kind of
    /// the request and the line of oto.ini that gives the alias. For another failure it is the first phone of the phrase,
    /// and the kind stays empty.</summary>
    Error RenderFailure(RenderJob job, PhraseEntry place, Exception e, string why)
    {
        var error = new Error
        {
            Code = ErrorCode.RenderFailed, Message = $"render failed: {why}", RefSeq = job.Seq,
            TrackId = job.TrackId, PartId = place.PartId, StartSec = place.StartSec, EndSec = place.EndSec,
        };
        var failed = RequestError(e);
        var phone = failed != null ? failed.Item?.phone : job.Phrase.phones.FirstOrDefault();
        if (phone == null) return error;
        if (failed != null)
        {
            error.Kind = failed.GetType().Name;
            error.OtoSet = phone.oto?.Set ?? "";
            error.OtoLine = OuInternals.OtoLineOf(phone.oto);
        }
        error.Alias = phone.oto?.Alias ?? phone.phoneme ?? "";
        error.Lyric = job.Phrase.notes.FirstOrDefault(n => phone.position < n.end)?.lyric ?? "";
        try { error.NoteId = NoteIdFor?.Invoke(place.PartId, place.Part, NoteIndexAt(place, job.Phrase, phone)) ?? 0; }
        catch (Exception lookup) { Log.Debug("the note of a failed phone is not known: {Message}", lookup.Message); }
        return error;
    }

    /// <summary>The index of the note of a phone of <paramref name="sung"/> in the part of <paramref name="place"/>, a phrase
    /// with the same content: the phones are the same, and their notes have other numbers.</summary>
    static int NoteIndexAt(PhraseEntry place, RenderPhrase sung, RenderPhone phone)
    {
        int at = Array.FindIndex(sung.phones, p => p.position == phone.position);
        return at >= 0 && at < place.Phrase.phones.Length ? place.Phrase.phones[at].noteIndex : phone.noteIndex;
    }

    static SynthRequestError? RequestError(Exception? e)
    {
        for (var x = e; x != null; x = x.InnerException)
        {
            if (x is SynthRequestError found) return found;
            if (x is AggregateException ag)
                foreach (var inner in ag.InnerExceptions)
                    if (RequestError(inner) is { } nested) return nested;
        }
        return null;
    }

    static bool MissesWorldline(Exception? e)
    {
        for (var x = e; x != null; x = x.InnerException)
            if (x is DllNotFoundException || (x is AggregateException ag && ag.InnerExceptions.Any(MissesWorldline))) return true;
        return false;
    }

    /// <summary>Render with an optional DiffSinger step override (policy.dsDraftSteps / dsFinalSteps, 0 = OpenUtau prefs).</summary>
    static RenderResult? RenderWith(IRenderer renderer, RenderPhrase phrase, RenderJob job, RenderProgress progress, int steps, CancellationTokenSource cts)
    {
        // draft: fewer diffusion steps for the acoustic AND the variance model (the variance pass dominates a cold phrase);
        // only one DiffSinger job is in flight (dsInFlight), so the temporary preference override cannot race
        int old = Preferences.Default.DiffSingerSteps, oldVar = Preferences.Default.DiffSingerStepsVariance;
        bool overrideSteps = steps > 0 && steps != old && renderer.SingerType == USingerType.DiffSinger;
        if (overrideSteps)
        {
            Preferences.Default.DiffSingerSteps = steps;
            if (job.Quality == PawUtau.Protocol.Quality.Draft) Preferences.Default.DiffSingerStepsVariance = Math.Min(oldVar, steps);
        }
        try { return renderer.Render(phrase, progress, job.Part.trackNo, cts).GetAwaiter().GetResult(); }
        finally
        {
            if (overrideSteps) { Preferences.Default.DiffSingerSteps = old; Preferences.Default.DiffSingerStepsVariance = oldVar; }
        }
    }

    void TrimCache(TrackRuntime tr)
    {
        long total = tr.Cache.Values.Sum(c => (long)c.Samples.Length);
        if (total <= MaxCachedSamples) return;
        foreach (var key in tr.Cache.Keys.ToArray())
        {
            if (total <= MaxCachedSamples) break;
            if (tr.States.TryGetValue(key, out var st) && st == PhraseStateKind.Rendering) continue;
            if (!tr.Cache.TryGetValue(key, out var c)) continue;
            total -= c.Samples.Length;
            tr.Cache.Remove(key);
        }
    }

    // ---- outbound ----------------------------------------------------------------------------------------------------------
    void SendAudio(TrackRuntime tr, PhraseEntry e, float[] samples, byte quality, ulong seq, byte channels = 1) =>
        conn.SendPhraseAudio(new PhraseAudio
        {
            TrackId = tr.Id, PhraseHash = e.Key, StartSec = e.StartSec, SampleRate = SampleRate,
            Channels = channels, Quality = quality, Seq = seq, Purpose = Purpose.Phrase,
        }, samples);

    /// <summary>Complete current phrase list of a track: time ordered, one entry per phrase.</summary>
    void PublishLayout(TrackRuntime tr, bool hasPhrases = false)
    {
        if (hasPhrases) tr.Quiet = false;
        if (tr.Quiet) return;   // nothing known yet on this connection: keep the extension's clips alive
        var entries = tr.Entries.ToArray();
        // The extension drops the clip of every key that leaves the layout (protocol 7.2). Forget that its audio was sent,
        // so it is pushed again if the key comes back (a muted/removed part that returns, an undo, a moved item).
        var live = new HashSet<ulong>(entries.Select(e => e.Key));
        foreach (var key in tr.Sent.Keys.Where(k => !live.Contains(k)).ToArray()) tr.Sent.Remove(key);
        conn.Send(new ProtoPhraseLayout
        {
            TrackId = tr.Id,
            Seq = tr.Seq,
            Phrases = entries.Select(e => new PhraseState
            {
                Hash = e.Key, StartSec = e.StartSec, EndSec = e.EndSec,
                State = tr.States.TryGetValue(e.Hash, out var st) ? st : PhraseStateKind.Pending,
            }).ToArray(),
        });
    }

    /// <summary>Rendered pitch on the 5-tick curve grid, in cents (MIDI 60 = 6000), part-relative ticks, &lt;0 = no data.</summary>
    /// <summary>
    /// The pitch the phrase is actually sung with (its final pitch array: notes + transitions + vibrato + PITD, or the AI
    /// pitch + PITD in AI mode), on the 5-tick grid relative to the part. This is what the editor draws over the notes.
    /// </summary>
    void SendSungPitch(PhraseEntry place, ulong seq, RenderPhrase phrase)
    {
        try
        {
            var p = phrase.pitches;
            if (p == null || p.Length == 0) return;
            int first = place.Phrase.position - place.Part.position - place.Phrase.leading;   // part tick of p[0] (5-tick spacing)
            int startTick = (int)Math.Floor((double)first / TickStep) * TickStep;
            int lead = (first - startTick) / TickStep;
            var cents = new float[p.Length + lead];
            for (int i = 0; i < lead; i++) cents[i] = -1f;
            Array.Copy(p, 0, cents, lead, p.Length);
            conn.Send(new RenderedPitch
            {
                PartId = place.PartId, Seq = seq, TickStep = TickStep, StartTick = startTick,
                Cents = Codec.PackF32(cents),
            });
        }
        catch (Exception e)
        {
            Log.Warning("sung pitch for {Hash:x16} unavailable: {Message}", place.Hash, e.Message);
        }
    }

    void SendRenderedPitch(RenderJob job, IRenderer renderer)
    {
        try
        {
            var rp = renderer.LoadRenderedPitch(job.Phrase);
            if (rp?.tones == null || rp.ticks == null || rp.tones.Length == 0 || rp.ticks.Length == 0) return;
            int offset = job.Phrase.position - job.Part.position;
            double firstTick = rp.ticks[0] + offset;
            double lastTick = rp.ticks[^1] + offset;
            int startTick = (int)Math.Floor(firstTick / TickStep) * TickStep;
            int endTick = (int)Math.Ceiling(lastTick / TickStep) * TickStep;
            if (endTick <= startTick) return;
            int n = (endTick - startTick) / TickStep + 1;
            if (n > 4 * 1024 * 1024) return;
            var cents = new float[n];
            Array.Fill(cents, -1f);
            for (int k = 0; k < rp.tones.Length; k++)
            {
                if (rp.voiced != null && k < rp.voiced.Length && !rp.voiced[k]) continue;
                double t0 = rp.ticks[k] + offset, y0 = rp.tones[k] * 100.0;
                double t1 = k + 1 < rp.tones.Length ? rp.ticks[k + 1] + offset : t0;
                double y1 = k + 1 < rp.tones.Length ? rp.tones[k + 1] * 100.0 : y0;
                int i0 = Math.Max(0, (int)Math.Round((t0 - startTick) / TickStep));
                int i1 = Math.Min(n - 1, (int)Math.Round((t1 - startTick) / TickStep));
                if (i1 < i0) i1 = i0;
                if (i1 == i0 && t1 > t0) i1 = Math.Min(n - 1, i0 + 1);
                for (int i = i0; i <= i1; i++)
                {
                    double f = t1 > t0 ? (startTick + i * TickStep - t0) / (t1 - t0) : 0;
                    cents[i] = (float)(y0 + (y1 - y0) * Math.Clamp(f, 0, 1));
                }
            }
            conn.Send(new RenderedPitch
            {
                PartId = job.PartId, Seq = job.Seq, TickStep = TickStep, StartTick = startTick,
                Cents = Codec.PackF32(cents),
            });
        }
        catch (Exception e)
        {
            Log.Debug("rendered pitch unavailable for phrase {Hash:x16}: {Message}", job.Hash, e.Message);
        }
    }

    // ---- helpers -----------------------------------------------------------------------------------------------------------
    TrackRuntime Track(string trackId, ulong seq)
    {
        if (!tracks.TryGetValue(trackId, out var tr))
        {
            tr = new TrackRuntime { Id = trackId };
            tracks[trackId] = tr;
        }
        if (seq > tr.Seq) tr.Seq = seq;
        return tr;
    }

    static PartRuntime Part(TrackRuntime tr, string partId)
    {
        if (!tr.Parts.TryGetValue(partId, out var pr))
        {
            pr = new PartRuntime { PartId = partId };
            tr.Parts[partId] = pr;
        }
        return pr;
    }

    public void Dispose()
    {
        stopping = true;
        lock (gate)
        {
            renders.CancelWaiting(_ => true);
            Monitor.PulseAll(gate);
        }
        var deadline = DateTime.UtcNow + TimeSpan.FromSeconds(5);
        foreach (var t in workers)
        {
            var left = deadline - DateTime.UtcNow;
            t.Join(left > TimeSpan.Zero ? left : TimeSpan.Zero);
        }
    }
}
