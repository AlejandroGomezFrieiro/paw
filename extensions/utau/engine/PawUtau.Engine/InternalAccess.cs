using System.Reflection;
using OpenUtau.Core.Render;
using OpenUtau.Core.Ustx;

namespace PawUtau.Engine;

/// <summary>
/// The few OpenUtau.Core internals the engine needs, reached by reflection (cached FieldInfo/MethodInfo; validated once at startup
/// so a version bump of the submodule fails loudly before Hello instead of mid-render):
///   RenderPhrase.renderer              (internal field)   - to call IRenderer.Render per phrase instead of RenderMixdown
///   UVoicePart.phraseGeneration        (internal field)   - generation of the newest phrase build requested for the part
///   UVoicePart.WaitPhraseSource(TimeSpan) (internal)      - blocks until the async PhraseSourceBuilder applied that generation
///   RenderPhrase.cacheFiles            (private field)    - the files of a phrase in the cache on disk
/// Everything else (IRenderer, RenderPhrase.hash/Layout/phones, UVoicePart.renderPhrases, PhonemesUpToDate) is public.
/// Why reflection and not [assembly: IgnoresAccessChecksTo]: Roslyn does not honour the attribute at compile time, so the generator
/// package would be needed to rewrite a reference assembly; a few reflected members are less moving parts.
/// </summary>
public static class OuInternals
{
    const BindingFlags NP = BindingFlags.NonPublic | BindingFlags.Public | BindingFlags.Instance;
    static readonly FieldInfo rendererField = typeof(RenderPhrase).GetField("renderer", NP) ?? throw Missing("RenderPhrase.renderer");
    static readonly FieldInfo generationField = typeof(UVoicePart).GetField("phraseGeneration", NP) ?? throw Missing("UVoicePart.phraseGeneration");
    static readonly FieldInfo notesTimestampField = typeof(UVoicePart).GetField("notesTimestamp", NP) ?? throw Missing("UVoicePart.notesTimestamp");
    static readonly FieldInfo phonemesTimestampField = typeof(UVoicePart).GetField("phonemesTimestamp", NP) ?? throw Missing("UVoicePart.phonemesTimestamp");
    static readonly MethodInfo waitMethod = typeof(UVoicePart).GetMethod("WaitPhraseSource", NP) ?? throw Missing("UVoicePart.WaitPhraseSource");

    static readonly FieldInfo cacheFilesField = typeof(RenderPhrase).GetField("cacheFiles", NP) ?? throw Missing("RenderPhrase.cacheFiles");

    static readonly FieldInfo? otoField = typeof(UOto).GetField("oto", NP);

    /// <summary>The line (from 1) of oto.ini that gives an alias of a classic voicebank, or 0 when OpenUtau keeps none.
    /// UOto keeps its line of oto.ini in a private field: a newer OpenUtau without it only loses the line.</summary>
    public static int OtoLineOf(UOto? oto) =>
        oto != null && otoField?.GetValue(oto) is OpenUtau.Classic.Oto { FileTrace: { } trace } ? trace.lineNumber + 1 : 0;

    static Exception Missing(string what) => new MissingMemberException("OpenUtau.Core internal changed, cannot find " + what);

    /// <summary>Forces the static constructor (and thus the reflection lookups) to run.</summary>
    public static void SelfCheck() { _ = rendererField; _ = notesTimestampField; _ = phonemesTimestampField; }

    /// <summary>Delete the files of a phrase in the cache on disk, those of its phones too, while no phrase renders
    /// (<see cref="FreshRender"/>). <c>RenderPhrase.DeleteCacheFiles</c> also empties the frequency tables of the singer,
    /// which other threads read with no lock when they build phrases, and which no render reads.</summary>
    public static void DeleteCacheFiles(RenderPhrase p)
    {
        foreach (var name in ((List<string>)cacheFilesField.GetValue(p)!).ToArray())
            foreach (var file in Directory.EnumerateFiles(OpenUtau.Core.PathManager.Inst.CachePath, $"{name}*").ToArray())
                try { File.Delete(file); }
                catch (Exception e) { Serilog.Log.Warning("cannot delete {File}: {Message}", file, e.Message); }
    }

    public static IRenderer RendererOf(RenderPhrase p) => (IRenderer)rendererField.GetValue(p)!;
    public static long GenerationOf(UVoicePart p) => (long)generationField.GetValue(p)!;
    public static bool WaitPhraseSource(UVoicePart p, TimeSpan timeout) => (bool)waitMethod.Invoke(p, new object[] { timeout })!;

    /// <summary>
    /// Makes <see cref="UVoicePart.PhonemesUpToDate"/> false, so a direct validate of a temporary (audition) part runs the
    /// phoneme pass but does not hand a throwaway phrase build to the shared PhraseSourceBuilder.
    /// </summary>
    public static void MarkPhonemesStale(UVoicePart p)
    {
        notesTimestampField.SetValue(p, 1L);
        phonemesTimestampField.SetValue(p, 0L);
    }

    public static RenderPhrase[] PhrasesOf(UVoicePart p)
    {
        lock (p) return p.renderPhrases.ToArray();
    }
}
