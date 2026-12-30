namespace PawUtau.Engine;

/// <summary>The vibrato that a note asks for: the note in ticks of the song, and the cents of its vibrato at a place from
/// 0 to 1 of the note.</summary>
public readonly record struct NoteVibrato(int Start, int Duration, Func<float, float> Cents);

/// <summary>What a pitch model sang for a phrase: tones (semitones) at ticks of the phrase. The model sings no pitch where
/// <paramref name="Voiced"/> is false.</summary>
public readonly record struct SungTones(float[] Ticks, float[] Tones, bool[]? Voiced)
{
    public bool HasTones => Ticks != null && Tones != null && Tones.Length > 1 && Ticks.Length == Tones.Length;
}

/// <summary>The pitch curves of a phrase: cents, with a point each <see cref="Interval"/> ticks.</summary>
public static class PitchCurve
{
    public const int Interval = 5;

    /// <summary>The cents that the vibrato of the notes adds at each point of a curve of <paramref name="points"/> points
    /// from tick <paramref name="first"/> of the song, or null when no note of the curve has a vibrato.</summary>
    public static float[]? Vibrato(int first, int points, IEnumerable<NoteVibrato> notes)
    {
        float[]? cents = null;
        foreach (var note in notes)
        {
            int from = Math.Max(0, (int)Math.Ceiling((note.Start - first) / (double)Interval));
            int to = Math.Min(points, (note.Start + note.Duration - first) / Interval);
            if (from >= to) continue;
            cents ??= new float[points];
            for (int i = from; i < to; i++)
                cents[i] = note.Cents((first + i * Interval - note.Start) / (float)note.Duration);
        }
        return cents;
    }

    /// <summary>The curve that sings the tones of a pitch model with what the user asked for on top: the cents of
    /// <paramref name="added"/> (the drawn pitch and the vibrato of the notes). Where the model sings no pitch, the curve is
    /// <paramref name="written"/>, the pitch of the notes, which has them already. The first point is
    /// <paramref name="leading"/> ticks before the phrase.</summary>
    public static float[] Over(SungTones sung, float[] written, int leading, params float[]?[] added)
    {
        var curve = (float[])written.Clone();
        var (ticks, tones, voiced) = sung;
        int k = 0;
        for (int i = 0; i < curve.Length; i++)
        {
            double t = (double)i * Interval - leading;
            while (k + 1 < ticks.Length && ticks[k + 1] <= t) k++;
            if (t < ticks[0] || t > ticks[^1] || (voiced != null && k < voiced.Length && !voiced[k])) continue;
            double tone = tones[k];
            if (k + 1 < ticks.Length && ticks[k + 1] > ticks[k])
                tone += (tones[k + 1] - tones[k]) * Math.Clamp((t - ticks[k]) / (ticks[k + 1] - ticks[k]), 0, 1);
            double cents = tone * 100;
            foreach (var curveAdded in added)
                if (curveAdded != null && i < curveAdded.Length) cents += curveAdded[i];
            curve[i] = (float)cents;
        }
        return curve;
    }

    /// <summary>What <paramref name="curve"/> has more than <paramref name="from"/>: the pitch that the user drew.</summary>
    public static float[] Difference(float[] curve, float[] from)
    {
        var cents = new float[curve.Length];
        for (int i = 0; i < Math.Min(curve.Length, from.Length); i++) cents[i] = curve[i] - from[i];
        return cents;
    }
}
