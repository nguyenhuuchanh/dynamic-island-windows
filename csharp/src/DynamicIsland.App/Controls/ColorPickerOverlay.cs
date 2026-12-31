using System.Windows;
using System.Windows.Input;
using System.Windows.Media;
using DynamicIsland.App.Native;
using WpfColor = System.Windows.Media.Color;
using WpfCursors = System.Windows.Input.Cursors;

namespace DynamicIsland.App.Controls;

public sealed class ColorPickerOverlay : Window
{
    private readonly Action<WpfColor?> _onPicked;
    private bool _finished;

    public ColorPickerOverlay(Action<WpfColor?> onPicked)
    {
        _onPicked = onPicked;

        WindowStyle = WindowStyle.None;
        AllowsTransparency = true;
        Background = new SolidColorBrush(WpfColor.FromArgb(1, 0, 0, 0));
        Topmost = true;
        ShowInTaskbar = false;
        ResizeMode = ResizeMode.NoResize;
        Cursor = WpfCursors.Cross;

        Left = SystemParameters.VirtualScreenLeft;
        Top = SystemParameters.VirtualScreenTop;
        Width = SystemParameters.VirtualScreenWidth;
        Height = SystemParameters.VirtualScreenHeight;

        PreviewMouseLeftButtonDown += OnLeftClick;
        PreviewMouseRightButtonDown += (_, e) =>
        {
            e.Handled = true;
            Finish(null);
        };
        PreviewKeyDown += (_, e) =>
        {
            if (e.Key == Key.Escape)
            {
                e.Handled = true;
                Finish(null);
            }
        };
        Loaded += (_, _) => Activate();
    }

    private void OnLeftClick(object sender, MouseButtonEventArgs e)
    {
        e.Handled = true;
        if (_finished) return;

        var pt = Win32Interop.GetCursorPoint();
        Hide();
        var (r, g, b) = Win32Interop.SampleScreenPixel(pt.X, pt.Y);
        Finish(WpfColor.FromRgb(r, g, b));
    }

    private void Finish(WpfColor? color)
    {
        if (_finished) return;
        _finished = true;
        try { Close(); } catch { }
        _onPicked(color);
    }
}
