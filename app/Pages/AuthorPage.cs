using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
namespace Hyprdows;

public sealed class AuthorPage : Page
{
    const string Repo = "https://github.com/rafiferdos/hyprdows";

    // links open in the browser: the app itself never goes online (SECURITY.md)
    static void Open(string url) { try { System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(url) { UseShellExecute = true }); } catch { } }

    public AuthorPage()
    {
        Content = Ui.Page("Author", "The person behind Hyprdows.", b =>
        {
            var photo = new Microsoft.UI.Xaml.Shapes.Ellipse { Width = 112, Height = 112, Fill = new ImageBrush { ImageSource = new BitmapImage(new Uri("ms-appx:///Assets/author.png")) { DecodePixelWidth = 224 }, Stretch = Stretch.UniformToFill } };
            Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(photo, "Photo of MD. Rafi Ferdos");
            var who = new StackPanel { Spacing = 4, VerticalAlignment = VerticalAlignment.Center, MaxWidth = 460, Children = {
                new TextBlock { Text = "MD. Rafi Ferdos", Style = (Style)Application.Current.Resources["TitleTextBlockStyle"], TextWrapping = TextWrapping.Wrap },
                new TextBlock { Text = "MERN stack developer and React enthusiast from Dhaka, Bangladesh. Builds web apps with TypeScript and Next.js.", Style = Ui.Themed("SecondaryText"), TextWrapping = TextWrapping.Wrap },
                new Wrap(Ui.Btn("GitHub", () => Open("https://github.com/rafiferdos"), "\uE943"), Ui.Btn("Portfolio", () => Open("https://rafiferdos.vercel.app/"), "\uE774")) { Margin = new Thickness(0, 8, 0, 0) } } };
            b.Children.Add(new Border { CornerRadius = new CornerRadius(8), BorderThickness = new Thickness(1), Style = Ui.Themed("Panel"), Padding = new Thickness(24), Child = new Wrap(photo, who) { Gap = 24 } });

            b.Children.Add(Ui.Section("Support"));
            var star = Ui.Btn("Star on GitHub", () => Open(Repo), "\uE735", true);
            star.Padding = new Thickness(24, 12, 24, 12); star.FontSize = 16;
            b.Children.Add(new Border { CornerRadius = new CornerRadius(8), BorderThickness = new Thickness(1), Style = Ui.Themed("Panel"), Padding = new Thickness(24), Child = new StackPanel { Spacing = 14, Children = {
                new TextBlock { Text = "Hyprdows is free and open source, and takes no money. If it makes your day a little smoother, a star is the nicest way to say so: it helps other people find it.", TextWrapping = TextWrapping.Wrap, MaxWidth = 620, HorizontalAlignment = HorizontalAlignment.Left },
                star } } });
            b.Children.Add(new Columns(
                Ui.Card("\uEBE8", "Something broken, or an idea?", "Tell me about it on GitHub.", Ui.Btn("Open an issue", () => Open(Repo + "/issues"), "\uE8A7")),
                Ui.Card("\uE8F1", "Built with the work of others", "Water ripple by Pawe\u0142 P\u0142\u00f3ciennik and Ribbed glass by gre, from gl-transitions (MIT). Recorded sounds by Kenney (CC0).",
                    Ui.Btn("Licences", () => { try { System.Diagnostics.Process.Start("notepad.exe", [Path.Combine(AppContext.BaseDirectory, "THIRD-PARTY-NOTICES.md")]); } catch { } }, "\uE8A5"))));
        });
    }
}
