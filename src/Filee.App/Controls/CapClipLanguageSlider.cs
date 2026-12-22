namespace Filee.App.Controls;

/// <summary>Minimal language slider with native-language tooltips.</summary>
public sealed class CapClipLanguageSlider : CapClipSegmentedSlider
{
    public CapClipLanguageSlider() : base([
        new Option("EN", "English"), new Option("FR", "Français"),
        new Option("AR", "العربية"), new Option("ES", "Español"),
    ], segment: 30) { }
}
