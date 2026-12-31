namespace DynamicIsland.Core;

public sealed class ClipboardHistoryStore
{
    public const int MaxItems = 6;
    public const int MaxTextLength = 4000;

    private static readonly string[] SecretPrefixes =
    {
        "ghp_",
        "github_pat_",
        "sk-",
        "AIza",
        "eyJ",
        "Bearer ",
        "-----BEGIN "
    };

    private readonly List<string> _items = new(MaxItems);

    public bool IsPaused { get; set; }
    public IReadOnlyList<string> Items => _items;

    public static bool IsSensitive(string text)
    {
        if (string.IsNullOrWhiteSpace(text)) return false;

        var trimmed = text.Trim();

        // 4-8 digit numeric OTP / PIN code
        if (trimmed.Length is >= 4 and <= 8 && trimmed.All(char.IsDigit))
        {
            return true;
        }

        // Known API key / JWT / PEM / Bearer prefixes
        for (var i = 0; i < SecretPrefixes.Length; i++)
        {
            if (trimmed.StartsWith(SecretPrefixes[i], StringComparison.OrdinalIgnoreCase))
            {
                return true;
            }
        }

        // Long whitespace-free high-entropy token (>= 32 chars with letters + digits/symbols)
        if (trimmed.Length >= 32 && !trimmed.Any(char.IsWhiteSpace))
        {
            // Allow normal HTTP/HTTPS URLs unless they contain obvious query secrets
            if (trimmed.StartsWith("http://", StringComparison.OrdinalIgnoreCase) ||
                trimmed.StartsWith("https://", StringComparison.OrdinalIgnoreCase))
            {
                return trimmed.Contains("token=", StringComparison.OrdinalIgnoreCase) ||
                       trimmed.Contains("key=", StringComparison.OrdinalIgnoreCase) ||
                       trimmed.Contains("secret=", StringComparison.OrdinalIgnoreCase) ||
                       trimmed.Contains("password=", StringComparison.OrdinalIgnoreCase);
            }

            var hasLetter = false;
            var hasDigitOrSym = false;
            for (var i = 0; i < trimmed.Length; i++)
            {
                var ch = trimmed[i];
                if (char.IsLetter(ch)) hasLetter = true;
                else if (char.IsDigit(ch) || ch is '-' or '_' or '+' or '/' or '=') hasDigitOrSym = true;
            }
            if (hasLetter && hasDigitOrSym)
            {
                return true;
            }
        }

        return false;
    }

    public bool TryPush(string? rawText)
    {
        if (IsPaused || string.IsNullOrWhiteSpace(rawText))
        {
            return false;
        }

        var trimmed = rawText.Trim();
        if (trimmed.Length == 0 || trimmed.Length > MaxTextLength || IsSensitive(trimmed))
        {
            return false;
        }

        var existingIdx = _items.IndexOf(trimmed);
        if (existingIdx == 0)
        {
            return false;
        }

        if (existingIdx > 0)
        {
            _items.RemoveAt(existingIdx);
        }

        _items.Insert(0, trimmed);
        if (_items.Count > MaxItems)
        {
            _items.RemoveRange(MaxItems, _items.Count - MaxItems);
        }

        return true;
    }

    public bool RemoveAt(int index)
    {
        if (index < 0 || index >= _items.Count) return false;
        _items.RemoveAt(index);
        return true;
    }

    public void Clear() => _items.Clear();
}
