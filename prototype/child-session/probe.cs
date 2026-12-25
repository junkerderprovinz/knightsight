// Throwaway probe that runs inside the child session and measures what an agent there could see.
using System;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows.Forms;

static class Probe
{
    static string Dir = Environment.GetEnvironmentVariable("KS_TISCH_DIR") ?? @"\\192.168.10.10\code\ablage\ks-tisch";
    static readonly string LogFile = Path.Combine(Dir, "probe.log");
    static Form form;
    static Label label;
    static int tick;
    static uint lastScreen, lastPrint;
    static DateTime begin;
    static int session;

    static void Log(string s)
    {
        try { File.AppendAllText(LogFile, DateTime.Now.ToString("HH:mm:ss.fff") + " " + s + "\r\n"); } catch { }
    }

    [DllImport("kernel32.dll")] static extern uint WTSGetActiveConsoleSessionId();
    [DllImport("wtsapi32.dll")] static extern bool WTSLogoffSession(IntPtr server, int session, bool wait);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr hwnd, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc proc, IntPtr p);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    delegate bool EnumProc(IntPtr h, IntPtr p);

    [STAThread]
    static void Main()
    {
        session = Process.GetCurrentProcess().SessionId;
        uint console = WTSGetActiveConsoleSessionId();
        if (session == console) { Log("console session " + session + ", probe does nothing"); return; }
        Log("probe start session=" + session + " console=" + console + " screen=" + Screen.PrimaryScreen.Bounds);
        Directory.CreateDirectory(Path.Combine(Dir, "shots"));
        form = new Form { Text = "KS Sonde", Left = 60, Top = 60, Width = 640, Height = 260, StartPosition = FormStartPosition.Manual, TopMost = true };
        label = new Label { Dock = DockStyle.Fill, Font = new Font("Segoe UI", 40), TextAlign = ContentAlignment.MiddleCenter };
        form.Controls.Add(label);
        var paint = new Timer { Interval = 250 };
        paint.Tick += (s, e) => label.Text = (tick++).ToString() + "  " + DateTime.Now.ToString("HH:mm:ss.f");
        var measure = new Timer { Interval = 1000 };
        measure.Tick += (s, e) => Measure();
        form.Shown += (s, e) => { begin = DateTime.Now; paint.Start(); measure.Start(); };
        Application.Run(form);
    }

    static int lastSecond = -1;
    static string lastState = "";

    static void Measure()
    {
        int t = (int)(DateTime.Now - begin).TotalSeconds;
        if (t == lastSecond) return;
        lastSecond = t;
        string screen, print;
        try
        {
            using (var b = new Bitmap(form.Width, form.Height))
            {
                using (var g = Graphics.FromImage(b)) g.CopyFromScreen(form.Left, form.Top, 0, 0, b.Size);
                uint h = Hash(b);
                screen = (h == lastScreen ? "same" : "new") + (Blank(b) ? "-blank" : "");
                lastScreen = h;
            }
        }
        catch (Exception ex) { screen = "err:" + ex.Message; }
        try
        {
            using (var b = new Bitmap(form.Width, form.Height))
            {
                bool ok;
                using (var g = Graphics.FromImage(b)) { IntPtr dc = g.GetHdc(); ok = PrintWindow(form.Handle, dc, 2); g.ReleaseHdc(dc); }
                uint h = Hash(b);
                print = (ok ? "" : "fail-") + (h == lastPrint ? "same" : "new") + (Blank(b) ? "-blank" : "");
                lastPrint = h;
            }
        }
        catch (Exception ex) { print = "err:" + ex.Message; }
        string state = "screen=" + screen + " printwindow=" + print;
        if (state != lastState || t % 15 == 0) Log("t=" + t + " " + state);
        lastState = state;

        At(t, 10, () => Shot(10));
        At(t, 20, () => StartFirefox(null));
        At(t, 30, () => { Windows(); Shot(30); });
        At(t, 34, () => StartFirefox(Path.Combine(Dir, "ff-profile")));
        At(t, 54, () => { Windows(); Shot(54); });
        At(t, 62, () => { foreach (var p in Process.GetProcessesByName("firefox").Where(p => p.SessionId == session)) { try { p.Kill(); } catch { } } Log("firefox closed"); });
        At(t, 90, () => Shot(90));
        At(t, 130, () => Shot(130));
        At(t, 180, () => Shot(180));
        if (t >= 210) { Log("probe logs off its session"); WTSLogoffSession(IntPtr.Zero, -1, false); Application.Exit(); }
    }

    static readonly System.Collections.Generic.HashSet<int> done = new System.Collections.Generic.HashSet<int>();

    static void At(int t, int when, Action a)
    {
        if (t >= when && done.Add(when)) a();
    }

    static void StartFirefox(string profile)
    {
        string exe = Environment.ExpandEnvironmentVariables(@"%LOCALAPPDATA%\Mozilla Firefox\firefox.exe");
        if (!File.Exists(exe)) exe = @"C:\Program Files\Mozilla Firefox\firefox.exe";
        string args = profile == null ? "about:blank" : "-no-remote -profile \"" + profile + "\" about:blank";
        if (profile != null) Directory.CreateDirectory(profile);
        try { var p = Process.Start(exe, args); Log("firefox started pid=" + p.Id + " args=" + args); }
        catch (Exception ex) { Log("firefox failed: " + ex.Message); }
    }

    static void Windows()
    {
        var mine = Process.GetProcesses().Where(p => p.SessionId == session).Select(p => (uint)p.Id).ToList();
        var titles = new StringBuilder();
        EnumWindows((h, p) =>
        {
            uint pid; GetWindowThreadProcessId(h, out pid);
            if (!IsWindowVisible(h) || !mine.Contains(pid)) return true;
            var s = new StringBuilder(256); GetWindowText(h, s, 256);
            string name = ""; try { name = Process.GetProcessById((int)pid).ProcessName; } catch { }
            if (s.Length > 0) titles.Append(" | " + name + ": " + s);
            return true;
        }, IntPtr.Zero);
        var ff = Process.GetProcessesByName("firefox");
        Log("windows" + titles);
        Log("firefox here=" + ff.Count(p => p.SessionId == session) + " elsewhere=" + ff.Count(p => p.SessionId != session));
    }

    static void Shot(int t)
    {
        try
        {
            var r = Screen.PrimaryScreen.Bounds;
            using (var b = new Bitmap(r.Width, r.Height))
            {
                using (var g = Graphics.FromImage(b)) g.CopyFromScreen(r.Location, Point.Empty, r.Size);
                b.Save(Path.Combine(Dir, "shots", "t" + t.ToString("000") + ".png"), ImageFormat.Png);
            }
            using (var b = new Bitmap(form.Width, form.Height))
            {
                using (var g = Graphics.FromImage(b)) { IntPtr dc = g.GetHdc(); PrintWindow(form.Handle, dc, 2); g.ReleaseHdc(dc); }
                b.Save(Path.Combine(Dir, "shots", "pw" + t.ToString("000") + ".png"), ImageFormat.Png);
            }
            Log("shot t=" + t);
        }
        catch (Exception ex)
        {
            Log("shot t=" + t + " err:" + ex.Message);
            try
            {
                using (var b = new Bitmap(form.Width, form.Height))
                {
                    using (var g = Graphics.FromImage(b)) { IntPtr dc = g.GetHdc(); PrintWindow(form.Handle, dc, 2); g.ReleaseHdc(dc); }
                    b.Save(Path.Combine(Dir, "shots", "pw" + t.ToString("000") + ".png"), ImageFormat.Png);
                }
                Log("printwindow shot t=" + t);
            }
            catch (Exception ex2) { Log("printwindow shot t=" + t + " err:" + ex2.Message); }
        }
    }

    static uint Hash(Bitmap b)
    {
        var d = b.LockBits(new Rectangle(0, 0, b.Width, b.Height), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        var bytes = new byte[d.Stride * d.Height];
        Marshal.Copy(d.Scan0, bytes, 0, bytes.Length);
        b.UnlockBits(d);
        uint h = 2166136261;
        foreach (var x in bytes) h = (h ^ x) * 16777619;
        return h;
    }

    static bool Blank(Bitmap b)
    {
        var first = b.GetPixel(b.Width / 2, b.Height / 2);
        for (int y = 0; y < b.Height; y += 7)
            for (int x = 0; x < b.Width; x += 7)
                if (b.GetPixel(x, y) != first) return false;
        return true;
    }
}
