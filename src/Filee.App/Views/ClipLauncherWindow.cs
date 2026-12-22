using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Platform.Storage;
using Filee.App.Services;
using Filee.Core.Conversion;
using Filee.Core.Formats;
using Filee.Core.Presets;

namespace Filee.App.Views;

/// <summary>Opens local videos and sounds directly in Filee's clip editor.</summary>
public sealed partial class ClipLauncherWindow : Window
{
    private readonly WindowService _windows = AppHost.Get<WindowService>();
    private readonly ConversionService _conversions = AppHost.Get<ConversionService>();
    private readonly List<string> _pending = [];
    private readonly LocalizationService _loc = AppHost.Get<LocalizationService>();
    private string _statusKey = "capclip.ready";

    public ClipLauncherWindow()
    {
        InitializeComponent();
        CapClipTheme.Connect(ThemeSelector);
        CapClipLanguage.Connect(LanguageSelector);
        _loc.LanguageChanged += OnLanguageChanged;
        Closed += (_, _) => _loc.LanguageChanged -= OnLanguageChanged;
        DragDrop.AddDragOverHandler(DropZone, (_, e) =>
        {
            var accepts = e.DataTransfer.Contains(DataFormat.File);
            e.DragEffects = accepts ? DragDropEffects.Copy : DragDropEffects.None;
            DropZone.Classes.Set("drop-active", accepts);
        });
        DragDrop.AddDragLeaveHandler(DropZone, (_, _) => DropZone.Classes.Remove("drop-active"));
        DragDrop.AddDropHandler(DropZone, (_, e) =>
        {
            DropZone.Classes.Remove("drop-active");
            OpenArguments(DraggedFiles.Local(e.DataTransfer));
        });
        Closing += (_, e) =>
        {
            if (_conversions.Jobs.Any(job => job.IsRunning))
            {
                e.Cancel = true;
                SetStatus("capclip.saving");
            }
        };
    }

    private void OnLanguageChanged(object? sender, EventArgs e) => SetStatus(_statusKey);

    private void SetStatus(string key)
    {
        _statusKey = key;
        StatusText.Text = _loc[key];
    }

    private void OnHeaderPressed(object? sender, PointerPressedEventArgs e)
    {
        if (e.GetCurrentPoint(this).Properties.IsLeftButtonPressed)
            BeginMoveDrag(e);
    }

    private void OnMinimize(object? sender, RoutedEventArgs e) => WindowState = WindowState.Minimized;
    private void OnClose(object? sender, RoutedEventArgs e) => Close();

    private async void OnOpen(object? sender, RoutedEventArgs e)
    {
        var files = await StorageProvider.OpenFilePickerAsync(new FilePickerOpenOptions
        {
            Title = _loc["capclip.open_title"],
            AllowMultiple = true,
            FileTypeFilter = [
                new FilePickerFileType(_loc["capclip.media_type"]) { Patterns = ["*.mp4", "*.mkv", "*.mov", "*.webm", "*.avi", "*.m4v", "*.wmv", "*.ts", "*.mp3", "*.wav", "*.flac", "*.m4a", "*.aac", "*.ogg", "*.opus"] },
                FilePickerFileTypes.All,
            ],
        });
        OpenArguments(files.Select(file => file.TryGetLocalPath()).OfType<string>());
    }

    public void OpenArguments(IEnumerable<string> arguments)
    {
        var candidates = arguments.Where(File.Exists).Distinct(StringComparer.OrdinalIgnoreCase).ToList();
        if (candidates.Count == 0)
        {
            if (_windows.ClipWindow is { } current)
                current.Activate();
            else
                Activate();
            return;
        }
        if (_windows.ClipWindow is { } active)
        {
            _pending.AddRange(candidates);
            active.Activate();
            return;
        }
        var planner = AppHost.Get<ConverterCatalog>().CreatePlanner();
        var files = candidates.Where(path => FormatRegistry.Detect(path) is { } format
            && (format.Category == FormatCategory.Video || format.IsSound)
            && ClipTool.CanCut(format.Id, planner)).ToList();
        if (files.Count == 0)
        {
            SetStatus("capclip.unsupported");
            return;
        }
        _windows.ShowClipWindow(files, BuiltInData.ClipPresets().Single());
        if (_windows.ClipWindow is not { } editor)
            return;
        editor.Topmost = false;
        editor.ConfigureCapClipTheme();
        Hide();
        editor.Closed += (_, _) =>
        {
            CapClipTheme.Refresh(ThemeSelector);
            CapClipLanguage.Refresh(LanguageSelector);
            Show();
            Activate();
            SetStatus("capclip.next");
            if (_pending.Count == 0)
                return;
            var next = _pending.ToArray();
            _pending.Clear();
            OpenArguments(next);
        };
    }
}
