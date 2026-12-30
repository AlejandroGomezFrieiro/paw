namespace PawUtau.Engine;

/// <summary>The options of a track that change its sound after its phrases are built: the hash of a phrase does not have
/// them. When one changes, the phrases of the track render again although their hashes are the same.</summary>
public static class SoundOptions
{
    static readonly string[] Names =
        { "pitchmode", "pitchshift", "unison", "unison_spacing", "unison_pitch", "unison_timing", "unison_level" };

    /// <summary>A text that is the same for options that sound the same. <paramref name="option"/> gives the value of an
    /// option, "" for none.</summary>
    public static string Key(Func<string, string> option) => string.Join(",", Names.Select(name => name + "=" + option(name)));
}
