namespace PawUtau.Engine;

/// <summary>A phone of a phrase as the ear gets it: its ticks from the start of the dyn curve of the phrase, and its volume,
/// 1 for the normal one.</summary>
public readonly record struct PhoneVolume(int Start, int End, float Volume);

/// <summary>Whether a phrase asks for sound. The user can make a phrase silent with the volume of its notes and with the dyn
/// curve, and such a phrase is no failure when it comes as silence.</summary>
public static class PhraseVolume
{
    /// <summary>The ticks between two points of the dyn curve of a phrase.</summary>
    const int Interval = 5;

    /// <summary>The highest level that nobody hears: 80 dB under full scale. The extension uses the same.</summary>
    public const float Silence = 1e-4f;

    /// <summary>Whether at least one phone can be heard: its volume times the dyn curve somewhere in it. No curve is the
    /// full level.</summary>
    public static bool AsksForSound(IEnumerable<PhoneVolume> phones, float[]? dynamics) =>
        phones.Any(phone => phone.Volume * Loudest(dynamics, phone.Start, phone.End) > Silence);

    static float Loudest(float[]? dynamics, int start, int end)
    {
        if (dynamics == null || dynamics.Length == 0) return 1;
        int last = dynamics.Length - 1;
        int from = Math.Clamp(start / Interval, 0, last);
        int to = Math.Clamp((end + Interval - 1) / Interval, from, last);
        return dynamics[from..(to + 1)].Max();
    }
}
