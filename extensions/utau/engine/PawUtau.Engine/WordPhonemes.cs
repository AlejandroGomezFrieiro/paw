using System.Globalization;
using System.Text;

namespace PawUtau.Engine;

/// <summary>What a note sings of one word: the syllable <paramref name="Index"/> (from 1) of <paramref name="Syllables"/>,
/// which make the word.</summary>
public sealed record WordPiece(int Index, string[] Syllables)
{
    public string Word => string.Concat(Syllables).TrimEnd('\'');
}

/// <summary>
/// The phonemes of a note that sings syllables of several words (`no_ad` in `u- no_ad`). OpenUtau's phonemizers find the
/// phonemes of one word for a note, and give the two words joined (`unoad`) the sounds of a word that is not there. Here each
/// word keeps the phonemes that the dictionary gives it alone, and each note takes those of its syllables.
/// </summary>
public static class WordPhonemes
{
    /// <summary>The phonemes of the syllables of a word: each syllable has its vowels and the consonants before them, and
    /// the last one the consonants at the end. A word with as many vowels as syllables gives one to each. Else a syllable
    /// takes as many vowels as it has vowel letters, when the word has a vowel for each letter, and else one, and the last
    /// syllable takes the rest.</summary>
    public static string[][] Share(string[] phonemes, Func<string, bool> isVowel, string[] syllables)
    {
        int vowels = phonemes.Count(isVowel);
        var takes = syllables.Select(s => Math.Max(1, Letters(s).Count(IsVowelLetter))).ToArray();
        if (vowels == syllables.Length || takes.Sum() != vowels) Array.Fill(takes, 1);
        takes[^1] = phonemes.Length;
        var shares = syllables.Select(_ => new List<string>()).ToArray();
        int at = 0, taken = 0;
        foreach (var phoneme in phonemes)
        {
            if (taken >= takes[at]) { at++; taken = 0; }
            shares[at].Add(phoneme);
            if (isVowel(phoneme)) taken++;
        }
        return shares.Select(s => s.ToArray()).ToArray();
    }

    /// <summary>The phonemes of a note that sings <paramref name="pieces"/>, or null when <paramref name="phonemesOf"/> knows
    /// no phonemes of one of the words.</summary>
    public static string[]? Of(IEnumerable<WordPiece> pieces, Func<string, string[]?> phonemesOf, Func<string, bool> isVowel)
    {
        var all = new List<string>();
        foreach (var piece in pieces)
        {
            if (piece.Index < 1 || piece.Index > piece.Syllables.Length) return null;
            if (phonemesOf(piece.Word) is not { Length: > 0 } phonemes) return null;
            all.AddRange(Share(phonemes, isVowel, piece.Syllables)[piece.Index - 1]);
        }
        return all.ToArray();
    }

    /// <summary>The letters of a text in lower case, without their accents.</summary>
    static IEnumerable<char> Letters(string text) => text.ToLowerInvariant().Normalize(NormalizationForm.FormD)
        .Where(c => CharUnicodeInfo.GetUnicodeCategory(c) != UnicodeCategory.NonSpacingMark);

    static bool IsVowelLetter(char c) => "aeiouаеиоуыэюяіє".Contains(c);
}
