using Avalonia;
using Avalonia.Animation;
using Avalonia.Animation.Easings;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Layout;
using Avalonia.Media;

namespace Filee.App.Controls;

/// <summary>A compact choice slider supporting direct selection, pointer dragging, and arrow keys.</summary>
public abstract class CapClipSegmentedSlider : UserControl
{
    protected sealed record Option(string Label, string Description, string? IconPath = null, string? ResourceKey = null);
    private readonly Grid _track;
    private readonly TranslateTransform _thumbPosition;
    private readonly Control[] _labels;
    private readonly Button[] _buttons;
    private readonly IDisposable?[] _foregroundBindings;
    private readonly double _segment;
    private int _selected;
    private int _shown = -1;
    private bool _dragging;
    public event Action<int>? SelectionChanged;

    public int SelectedIndex
    {
        get => _selected;
        set { _selected = Math.Clamp(value, 0, _buttons.Length - 1); ShowPosition(_selected); }
    }

    protected CapClipSegmentedSlider(IReadOnlyList<Option> options, double segment = 32, int defaultIndex = 0)
    {
        _segment = segment;
        _selected = defaultIndex;
        _labels = new Control[options.Count];
        _buttons = new Button[options.Count];
        _foregroundBindings = new IDisposable?[options.Count];
        Width = segment * options.Count + 8;
        Height = 36;
        FlowDirection = FlowDirection.LeftToRight;
        _track = new Grid();
        foreach (var _ in options) _track.ColumnDefinitions.Add(new ColumnDefinition(segment, GridUnitType.Pixel));
        var frame = new Border { BorderThickness = new Thickness(1), CornerRadius = new CornerRadius(18), Padding = new Thickness(3), Child = _track };
        frame.Bind(Border.BackgroundProperty, frame.GetResourceObservable("SurfaceAltBrush"));
        frame.Bind(Border.BorderBrushProperty, frame.GetResourceObservable("SubtleBorderBrush"));
        _thumbPosition = new TranslateTransform { X = segment * defaultIndex };
        _thumbPosition.Transitions = new Transitions { new DoubleTransition { Property = TranslateTransform.XProperty, Duration = TimeSpan.FromMilliseconds(160), Easing = new CubicEaseOut() } };
        var thumb = new Border
        {
            Width = segment, Height = 28, HorizontalAlignment = HorizontalAlignment.Left,
            VerticalAlignment = VerticalAlignment.Center, CornerRadius = new CornerRadius(15),
            RenderTransform = _thumbPosition, IsHitTestVisible = false,
        };
        thumb.Bind(Border.BackgroundProperty, thumb.GetResourceObservable("AccentBrush"));
        Grid.SetColumnSpan(thumb, options.Count);
        _track.Children.Add(thumb);
        for (var index = 0; index < options.Count; index++)
        {
            var chosen = index;
            var option = options[index];
            Control label = option.IconPath is { } geometry
                ? new PathIcon { Width = 15, Height = 15, Data = StreamGeometry.Parse(geometry) }
                : new TextBlock { Text = option.Label, FontSize = 11, FontWeight = FontWeight.SemiBold, VerticalAlignment = VerticalAlignment.Center };
            var button = new Button
            {
                Width = segment, Height = 28, Padding = new Thickness(0), BorderThickness = new Thickness(0),
                Background = Brushes.Transparent, CornerRadius = new CornerRadius(14), Content = label,
                HorizontalContentAlignment = HorizontalAlignment.Center, VerticalContentAlignment = VerticalAlignment.Center,
            };
            if (option.ResourceKey is { } key)
            {
                button.Bind(ToolTip.TipProperty, button.GetResourceObservable(key));
                button.Bind(AutomationProperties.NameProperty, button.GetResourceObservable(key));
            }
            else
            {
                ToolTip.SetTip(button, option.Description);
                AutomationProperties.SetName(button, option.Description);
            }
            button.Click += (_, _) => Select(chosen);
            Grid.SetColumn(button, index);
            _track.Children.Add(button);
            _buttons[index] = button;
            _labels[index] = label;
        }
        Content = frame;
        AddHandler(PointerPressedEvent, OnSliderPressed, RoutingStrategies.Tunnel);
        AddHandler(PointerMovedEvent, OnSliderMoved, RoutingStrategies.Tunnel);
        AddHandler(PointerReleasedEvent, OnSliderReleased, RoutingStrategies.Tunnel);
        KeyDown += (_, e) =>
        {
            if (e.Key is not (Key.Left or Key.Right)) return;
            Select(Math.Clamp(_selected + (e.Key == Key.Right ? 1 : -1), 0, _buttons.Length - 1));
            _buttons[_selected].Focus();
            e.Handled = true;
        };
        ShowPosition(_selected);
    }

    private int IndexAt(PointerEventArgs e) => Math.Clamp((int)(e.GetPosition(_track).X / _segment), 0, _buttons.Length - 1);

    private void OnSliderPressed(object? sender, PointerPressedEventArgs e)
    {
        if (!e.GetCurrentPoint(this).Properties.IsLeftButtonPressed) return;
        _dragging = true;
        e.Pointer.Capture(this);
        ShowPosition(IndexAt(e));
        e.Handled = true;
    }

    private void OnSliderMoved(object? sender, PointerEventArgs e)
    {
        if (!_dragging) return;
        ShowPosition(IndexAt(e));
        e.Handled = true;
    }

    private void OnSliderReleased(object? sender, PointerReleasedEventArgs e)
    {
        if (!_dragging) return;
        _dragging = false;
        Select(IndexAt(e));
        e.Pointer.Capture(null);
        e.Handled = true;
    }

    protected override void OnPointerCaptureLost(PointerCaptureLostEventArgs e)
    {
        base.OnPointerCaptureLost(e);
        _dragging = false;
        ShowPosition(_selected);
    }

    private void Select(int index)
    {
        if (_selected == index) { ShowPosition(index); return; }
        _selected = index;
        ShowPosition(index);
        SelectionChanged?.Invoke(index);
    }

    private void ShowPosition(int index)
    {
        if (_shown == index) return;
        _shown = index;
        _thumbPosition.X = index * _segment;
        for (var i = 0; i < _labels.Length; i++)
        {
            var key = i == index ? "OnAccentBrush" : "TextSecondaryBrush";
            _foregroundBindings[i]?.Dispose();
            _foregroundBindings[i] = _labels[i] switch
            {
                PathIcon icon => icon.Bind(PathIcon.ForegroundProperty, icon.GetResourceObservable(key)),
                TextBlock text => text.Bind(TextBlock.ForegroundProperty, text.GetResourceObservable(key)),
                _ => null,
            };
        }
    }
}
