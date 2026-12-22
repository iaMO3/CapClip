using Avalonia;
using Filee.App.Controls;
using Filee.Core.Settings;

namespace Filee.App.Services;

/// <summary>The four languages available in CapClip, with a saved selection shared by its windows.</summary>
internal static class CapClipLanguage
{
    private static readonly string[] Codes = ["en", "fr", "ar", "es"];

    internal static void Initialize()
    {
        var setting = AppHost.Get<UserDataStore>().Settings.Language;
        var resolved = LocalizationService.Resolve(setting);
        AppHost.Get<LocalizationService>().SetLanguage(Codes.Contains(resolved) ? resolved : "en");
    }

    internal static void Connect(CapClipLanguageSlider selector)
    {
        Refresh(selector);
        selector.SelectionChanged += _ =>
        {
            if (selector.SelectedIndex < 0 || selector.SelectedIndex >= Codes.Length) return;
            var loc = AppHost.Get<LocalizationService>();
            var code = Codes[selector.SelectedIndex];
            if (loc.Language == code) return;
            var store = AppHost.Get<UserDataStore>();
            store.Settings.Language = code;
            loc.SetLanguage(code);
            CapClipTheme.Apply();
            store.SaveSettings();
        };
    }

    internal static void Refresh(CapClipLanguageSlider selector) => selector.SelectedIndex = Math.Max(0, Array.IndexOf(Codes, AppHost.Get<LocalizationService>().Language));
}
