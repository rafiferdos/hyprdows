using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;
namespace Hyprdows;

/// A Windows 11 Settings-style row: glyph (or a small picture), title, description and a control on the right.
/// When the card is too narrow for both, the control moves below the text.
public sealed class SettingCard : ContentControl
{
    public static readonly DependencyProperty TitleProperty = DependencyProperty.Register(nameof(Title), typeof(string), typeof(SettingCard), new PropertyMetadata(""));
    public static readonly DependencyProperty DescriptionProperty = DependencyProperty.Register(nameof(Description), typeof(string), typeof(SettingCard), new PropertyMetadata(""));
    public static readonly DependencyProperty GlyphProperty = DependencyProperty.Register(nameof(Glyph), typeof(string), typeof(SettingCard), new PropertyMetadata("\uE713"));
    public static readonly DependencyProperty ArtProperty = DependencyProperty.Register(nameof(Art), typeof(FrameworkElement), typeof(SettingCard), new PropertyMetadata(null));
    public string Title { get => (string)GetValue(TitleProperty); set => SetValue(TitleProperty, value); }
    public string Description { get => (string)GetValue(DescriptionProperty); set => SetValue(DescriptionProperty, value); }
    public string Glyph { get => (string)GetValue(GlyphProperty); set => SetValue(GlyphProperty, value); }
    public FrameworkElement? Art { get => (FrameworkElement?)GetValue(ArtProperty); set => SetValue(ArtProperty, value); }

    /// Smallest width the title and description may be squeezed to before the control moves down.
    const double MinText = 170;
    FrameworkElement? _slot;

    protected override void OnApplyTemplate()
    {
        base.OnApplyTemplate();
        _slot = GetTemplateChild("Slot") as FrameworkElement;
        if (Description.Length == 0 && GetTemplateChild("Desc") is FrameworkElement d) d.Visibility = Visibility.Collapsed;
        if (GetTemplateChild("ArtHost") is Border host && GetTemplateChild("Icon") is FrameworkElement i)
        {
            // placed from code: an empty ContentPresenter here would fall back to showing Content a second time
            host.Child = Art;
            (Art == null ? (FrameworkElement)host : i).Visibility = Visibility.Collapsed;
        }
    }

    protected override Size MeasureOverride(Size available)
    {
        if (_slot != null && Content != null && !double.IsInfinity(available.Width))
        {
            _slot.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity)); // the control's natural width
            double lead = Art?.Width ?? 20;
            bool below = available.Width - lead - _slot.DesiredSize.Width - 70 < MinText; // 70 = padding + column gaps
            Grid.SetRow(_slot, below ? 1 : 0);
            Grid.SetColumn(_slot, below ? 1 : 2);
            Grid.SetColumnSpan(_slot, below ? 2 : 1);
            _slot.HorizontalAlignment = below ? HorizontalAlignment.Left : HorizontalAlignment.Right;
            _slot.Margin = new Thickness(0, below ? 10 : 0, 0, 0); // a margin, so an inline control leaves no gap
        }
        return base.MeasureOverride(available);
    }
}
