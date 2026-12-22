using Filee.Core.Settings;

namespace Filee.App.Controls;

/// <summary>The sun, system and moon appearance slider.</summary>
public sealed class CapClipThemeSlider : CapClipSegmentedSlider
{
    private static readonly ThemeMode[] Modes = [ThemeMode.Light, ThemeMode.System, ThemeMode.Dark];
    public ThemeMode Mode { get => Modes[SelectedIndex]; set => SelectedIndex = Math.Max(0, Array.IndexOf(Modes, value)); }

    public CapClipThemeSlider() : base([
        new Option("", "Light", "M11 0H13V4H11Z M11 20H13V24H11Z M0 11H4V13H0Z M20 11H24V13H20Z M3 4.4L4.4 3L7.2 5.8L5.8 7.2Z M16.8 18.2L18.2 16.8L21 19.6L19.6 21Z M16.8 5.8L19.6 3L21 4.4L18.2 7.2Z M3 19.6L5.8 16.8L7.2 18.2L4.4 21Z M12 6A6 6 0 1 0 12 18A6 6 0 1 0 12 6Z", "theme.mode.Light"),
        new Option("", "Automatic", "M2 3H22V17H2Z M4 5V15H20V5Z M10 17H14V20H17V22H7V20H10Z M12 6A4 4 0 1 0 12 14A4 4 0 1 0 12 6Z M12 8A2 2 0 1 1 12 12Z", "theme.mode.System"),
        new Option("", "Dark", "M19.3 17.6A9.3 9.3 0 0 1 7.1 4.1A9.5 9.5 0 1 0 19.3 17.6Z", "theme.mode.Dark"),
    ], defaultIndex: 1) { }
}
