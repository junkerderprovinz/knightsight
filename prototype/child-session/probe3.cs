// Throwaway probe for the child session: does real input reach a window there in every phase of the host?
using System;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows.Forms;

static class Probe
{
    static string Dir = Environment.GetEnvironmentVariable("KS_TISCH_DIR") ?? @"\\192.168.10.10\code\ablage\ks-tisch";
    static readonly string LogFile = Path.Combine(Dir, "probe.log");
    static Form form;
    static TextBox box;
    static Button button;
    static Label label;
    static int clicks, tick;
    static DateTime begin;

    static void Log(string s)
    {
        try { File.AppendAllText(LogFile, DateTime.Now.ToString("HH:mm:ss.fff") + " " + s + "\r\n"); } catch { }
    }

    [DllImport("kernel32.dll")] static extern uint WTSGetActiveConsoleSessionId();
    [DllImport("wtsapi32.dll")] static extern bool WTSLogoffSession(IntPtr server, int session, bool wait);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr hwnd, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll", SetLastError = true)] static extern uint SendInput(uint n, Input[] inputs, int size);
    [DllImport("user32.dll")] static extern IntPtr PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern IntPtr OpenInputDesktop(uint flags, bool inherit, uint access);
    [DllImport("user32.dll")] static extern bool CloseDesktop(IntPtr d);

    [StructLayout(LayoutKind.Sequential)]
    struct MouseInput { public int dx, dy; public uint data, flags, time; public IntPtr extra; }
    [StructLayout(LayoutKind.Sequential)]
    struct KeyInput { public ushort vk, scan; public uint flags, time; public IntPtr extra; public int pad1, pad2; }
    [StructLayout(LayoutKind.Explicit)]
    struct Union { [FieldOffset(0)] public MouseInput m; [FieldOffset(0)] public KeyInput k; }
    [StructLayout(LayoutKind.Sequential)]
    struct Input { public uint type; public Union u; }

    [STAThread]
    static void Main()
    {
        int session = Process.GetCurrentProcess().SessionId;
        uint console = WTSGetActiveConsoleSessionId();
        if (session == console) { Log("console session " + session + ", probe does nothing"); return; }
        Log("probe start session=" + session + " console=" + console);
        Directory.CreateDirectory(Path.Combine(Dir, "shots"));
        form = new Form { Text = "KS Sonde Eingabe", Left = 60, Top = 60, Width = 640, Height = 300, StartPosition = FormStartPosition.Manual, TopMost = true };
        label = new Label { Left = 20, Top = 20, Width = 600, Height = 60, Font = new Font("Segoe UI", 28) };
        box = new TextBox { Left = 20, Top = 100, Width = 380, Font = new Font("Segoe UI", 20) };
        button = new Button { Left = 420, Top = 96, Width = 180, Height = 50, Text = "Klicks: 0", Font = new Font("Segoe UI", 14) };
        button.Click += (s, e) => button.Text = "Klicks: " + (++clicks);
        form.Controls.AddRange(new Control[] { label, box, button });
        var paint = new Timer { Interval = 250 };
        paint.Tick += (s, e) => label.Text = (tick++) + "  " + DateTime.Now.ToString("HH:mm:ss.f");
        var step = new Timer { Interval = 500 };
        step.Tick += (s, e) => Step();
        form.Shown += (s, e) => { begin = DateTime.Now; paint.Start(); step.Start(); };
        Application.Run(form);
    }

    static readonly System.Collections.Generic.HashSet<int> done = new System.Collections.Generic.HashSet<int>();

    static void At(int t, int when, Action a)
    {
        if (t >= when && done.Add(when)) a();
    }

    static void Step()
    {
        int t = (int)(DateTime.Now - begin).TotalSeconds;
        foreach (var p in new[] { new { at = 40, tag = "n" }, new { at = 90, tag = "m" }, new { at = 130, tag = "h" }, new { at = 180, tag = "d" } })
        {
            var x = p;
            At(t, x.at, () => Real(x.tag));
            At(t, x.at + 3, () => Report("real " + x.tag, x.at));
            At(t, x.at + 5, () => Posted(x.tag.ToUpper()));
            At(t, x.at + 7, () => Report("posted " + x.tag.ToUpper(), x.at + 7));
        }
        if (t >= 210) { Log("probe logs off its session"); WTSLogoffSession(IntPtr.Zero, -1, false); Application.Exit(); }
    }

    // SendInput as a person would type: focus, click into the box, type, click the button.
    static void Real(string tag)
    {
        IntPtr desk = OpenInputDesktop(0, false, 0x0100);
        Log("real " + tag + " inputDesktop=" + (desk != IntPtr.Zero) + " lastError=" + Marshal.GetLastWin32Error());
        if (desk != IntPtr.Zero) CloseDesktop(desk);
        bool fg = SetForegroundWindow(form.Handle);
        uint sent = Click(box) + Type(tag) + Click(button);
        int err = Marshal.GetLastWin32Error();
        Log("real " + tag + " setForeground=" + fg + " foregroundIsProbe=" + (GetForegroundWindow() == form.Handle) + " sent=" + sent + " lastError=" + err);
    }

    static uint Click(Control c)
    {
        var p = c.PointToScreen(new Point(c.Width / 2, c.Height / 2));
        SetCursorPos(p.X, p.Y);
        var down = new Input { type = 0 }; down.u.m.flags = 0x0002;
        var up = new Input { type = 0 }; up.u.m.flags = 0x0004;
        return SendInput(2, new[] { down, up }, Marshal.SizeOf(typeof(Input)));
    }

    static uint Type(string text)
    {
        uint n = 0;
        foreach (char ch in text)
        {
            var down = new Input { type = 1 }; down.u.k.scan = ch; down.u.k.flags = 0x0004;
            var up = new Input { type = 1 }; up.u.k.scan = ch; up.u.k.flags = 0x0004 | 0x0002;
            n += SendInput(2, new[] { down, up }, Marshal.SizeOf(typeof(Input)));
        }
        return n;
    }

    // The background route KnightSight uses today: window messages, no focus, no cursor.
    static void Posted(string tag)
    {
        foreach (char ch in tag) PostMessage(box.Handle, 0x0102, (IntPtr)ch, (IntPtr)1);
        PostMessage(button.Handle, 0x00F5, IntPtr.Zero, IntPtr.Zero);
        Log("posted " + tag);
    }

    static void Report(string what, int t)
    {
        Log(what + " -> box=\"" + box.Text + "\" clicks=" + clicks);
        try
        {
            using (var b = new Bitmap(form.Width, form.Height))
            {
                using (var g = Graphics.FromImage(b)) { IntPtr dc = g.GetHdc(); PrintWindow(form.Handle, dc, 2); g.ReleaseHdc(dc); }
                b.Save(Path.Combine(Dir, "shots", "in" + t.ToString("000") + ".png"), ImageFormat.Png);
            }
        }
        catch (Exception ex) { Log("shot err:" + ex.Message); }
    }
}
