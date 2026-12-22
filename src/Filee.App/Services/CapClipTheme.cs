using Filee.App.Controls;
using Filee.Core.Settings;

namespace Filee.App.Services;

/// <summary>Digital Rise's palette and the saved application-wide theme preference.</summary>
internal static class CapClipTheme
{
    private static readonly CustomTheme Palette = new()
    {
        Light = new Dictionary<string, string>
        {
            ["page"] = "#F1F5FA", ["surface"] = "#FFFFFF", ["surfaceAlt"] = "#E3EAF2",
            ["border"] = "#CBD7E3", ["text"] = "#101419", ["textSecondary"] = "#475B70",
        },
        Dark = new Dictionary<string, string>
        {
            ["page"] = "#101419", ["surface"] = "#1A222B", ["surfaceAlt"] = "#263441",
            ["border"] = "#344454", ["text"] = "#F1F5FA", ["textSecondary"] = "#B7C4D3",
        },
    };

    internal static void Apply()
    {
        var settings = AppHost.Get<UserDataStore>().Settings.Theme;
        settings.Accent = "#558AC7";
        settings.PresetKey = null;
        settings.Style = ThemeStyle.Soft;
        var language = AppHost.Get<LocalizationService>().Language;
        AppHost.Get<ThemeService>().Apply(settings, language, Palette);
    }

    internal static void Connect(CapClipThemeSlider selector)
    {
        Refresh(selector);
        selector.SelectionChanged += _ =>
        {
            var store = AppHost.Get<UserDataStore>();
            var mode = selector.Mode;
            if (store.Settings.Theme.Mode == mode) return;
            store.Settings.Theme.Mode = mode;
            Apply();
            store.SaveSettings();
        };
    }

    internal static void Refresh(CapClipThemeSlider selector) => selector.Mode = AppHost.Get<UserDataStore>().Settings.Theme.Mode;
}
