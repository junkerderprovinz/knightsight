// Throwaway prototype for a KnightSight child session. Not part of KnightSight.
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Forms;

[ComImport, Guid("302D8188-0052-4807-806A-362B628F9AC5"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMsRdpExtendedSettings
{
    void PutProperty([MarshalAs(UnmanagedType.BStr)] string name, [In] ref object value);
    object GetProperty([MarshalAs(UnmanagedType.BStr)] string name);
}

class Rdp : AxHost
{
    public Rdp() : base("8b918b82-7985-4c24-89df-c33ad2bbfbcd") { }
    public object Ocx { get { return GetOcx(); } }
}

static class Host
{
    static string Dir = Environment.GetEnvironmentVariable("KS_TISCH_DIR") ?? @"\\192.168.10.10\code\ablage\ks-tisch";
    static readonly string LogFile = Path.Combine(Dir, "host.log");
    static Form form;
    static dynamic ocx;

    static void Log(string s)
    {
        try { File.AppendAllText(LogFile, DateTime.Now.ToString("HH:mm:ss.fff") + " " + s + "\r\n"); } catch { }
    }

    [DllImport("wtsapi32.dll", SetLastError = true)] static extern bool WTSIsChildSessionsEnabled(out bool on);
    [DllImport("wtsapi32.dll", SetLastError = true)] static extern bool WTSGetChildSessionId(out uint id);

    [STAThread]
    static void Main(string[] args)
    {
        string mode = args.Length > 0 ? args[0] : "connect";
        bool on; uint child;
        bool a = WTSIsChildSessionsEnabled(out on);
        bool b = WTSGetChildSessionId(out child);
        Log("mode=" + mode + " session=" + System.Diagnostics.Process.GetCurrentProcess().SessionId + " childEnabled=" + (a ? on.ToString() : "err" + Marshal.GetLastWin32Error()) + " childId=" + (b ? child.ToString() : "none"));
        if (mode == "status") return;

        string user = Environment.UserName, password = null;
        if (mode == "connect")
        {
            password = Prompt(user);
            if (password == null) { Log("credential prompt cancelled"); return; }
            Log("credential prompt answered");
        }

        form = new Form { Text = "KnightSight eigener Tisch (Prototyp)", Width = 1300, Height = 860 };
        var rdp = new Rdp { Dock = DockStyle.Fill };
        ((System.ComponentModel.ISupportInitialize)rdp).BeginInit();
        form.Controls.Add(rdp);
        ((System.ComponentModel.ISupportInitialize)rdp).EndInit();
        form.Shown += (s, e) =>
        {
            try
            {
                ocx = rdp.Ocx;
                ocx.Server = "localhost";
                ocx.UserName = user;
                ocx.DesktopWidth = 1280;
                ocx.DesktopHeight = 800;
                ocx.AdvancedSettings9.EnableCredSspSupport = password != null;
                ocx.AdvancedSettings9.AuthenticationLevel = 0;
                if (password != null) ocx.AdvancedSettings9.ClearTextPassword = password;
                object yes = true;
                ((IMsRdpExtendedSettings)ocx).PutProperty("ConnectToChildSession", ref yes);
                Log("connect credssp=" + (password != null) + " child=" + ((IMsRdpExtendedSettings)ocx).GetProperty("ConnectToChildSession"));
                if (mode == "dry") { form.Close(); return; }
                ocx.Connect();
            }
            catch (Exception ex) { Log("connect failed: " + ex.GetType().Name + " " + ex.Message); }
            new Thread(Watch) { IsBackground = true }.Start();
        };
        Application.Run(form);
        Log("host exit");
    }

    static bool Contains(string path, string text)
    {
        try
        {
            using (var f = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
            using (var r = new StreamReader(f)) return r.ReadToEnd().Contains(text);
        }
        catch { return false; }
    }

    static void Ui(Action a) { try { form.Invoke(a); } catch (Exception ex) { Log("ui: " + ex.Message); } }

    static readonly System.Collections.Generic.HashSet<int> looked = new System.Collections.Generic.HashSet<int>();
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern bool GetCursorPos(out System.Drawing.Point p);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);

    // What the console session shows around each input the probe sends in the child session.
    static string Console1()
    {
        var s = new System.Text.StringBuilder(256);
        GetWindowText(GetForegroundWindow(), s, 256);
        System.Drawing.Point c; GetCursorPos(out c);
        return "foreground=\"" + s + "\" cursor=" + c.X + "," + c.Y;
    }

    static void Watch()
    {
        int last = -1;
        DateTime begin = DateTime.Now;
        DateTime? start = null;
        int phase = 0;
        string probeLog = Path.Combine(Dir, "probe.log");
        while ((DateTime.Now - begin).TotalMinutes < 15)
        {
            Thread.Sleep(500);
            int c = -1;
            Ui(() => { try { c = (int)ocx.Connected; } catch { } });
            if (c != last)
            {
                string why = "";
                if (c == 0) Ui(() => { try { why = " extendedReason=" + ocx.ExtendedDisconnectReason; } catch { } });
                Log("connected=" + c + why);
                last = c;
            }
            if (start == null && Contains(probeLog, " start "))
            {
                start = DateTime.Now;
                Log("probe started, phase normal");
            }
            if (start == null) continue;
            double t = (DateTime.Now - start.Value).TotalSeconds;
            if (phase == 0 && t >= 70) { phase = 1; Log("phase minimized"); Ui(() => form.WindowState = FormWindowState.Minimized); }
            if (phase == 1 && t >= 110) { phase = 2; Log("phase hidden"); Ui(() => form.Hide()); }
            if (phase == 2 && t >= 150) { phase = 3; Log("phase disconnected"); Ui(() => { try { ocx.Disconnect(); } catch (Exception ex) { Log("disconnect: " + ex.Message); } }); }
            if (phase == 3 && t >= 215) { Log("host done"); Ui(() => form.Close()); return; }
            foreach (int at in new[] { 38, 43, 88, 93, 128, 133, 178, 183 })
                if (t >= at && looked.Add(at)) Log("console t=" + at + " " + Console1());
        }
        Log("host timeout");
        Ui(() => form.Close());
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct CredUiInfo { public int cbSize; public IntPtr hwndParent; public string pszMessageText; public string pszCaptionText; public IntPtr hbmBanner; }

    [DllImport("credui.dll", CharSet = CharSet.Unicode)]
    static extern int CredUIPromptForWindowsCredentials(ref CredUiInfo info, int authError, ref uint package, IntPtr inBuf, uint inSize, out IntPtr outBuf, out uint outSize, ref bool save, int flags);
    [DllImport("credui.dll", CharSet = CharSet.Unicode)]
    static extern bool CredPackAuthenticationBuffer(int flags, string user, string pass, IntPtr buf, ref int size);
    [DllImport("credui.dll", CharSet = CharSet.Unicode)]
    static extern bool CredUnPackAuthenticationBuffer(int flags, IntPtr buf, uint size, StringBuilder user, ref int userLen, StringBuilder domain, ref int domainLen, StringBuilder pass, ref int passLen);
    [DllImport("ole32.dll")] static extern void CoTaskMemFree(IntPtr p);

    static string Prompt(string user)
    {
        int size = 0;
        CredPackAuthenticationBuffer(0, user, "", IntPtr.Zero, ref size);
        IntPtr inBuf = Marshal.AllocCoTaskMem(size);
        CredPackAuthenticationBuffer(0, user, "", inBuf, ref size);
        var info = new CredUiInfo { pszCaptionText = "KnightSight eigener Tisch (Prototyp)", pszMessageText = "Windows-Passwort für die zweite Sitzung. Es bleibt nur im Speicher dieses Fensters." };
        info.cbSize = Marshal.SizeOf(info);
        uint package = 0, outSize; IntPtr outBuf; bool save = false;
        int r = CredUIPromptForWindowsCredentials(ref info, 0, ref package, inBuf, (uint)size, out outBuf, out outSize, ref save, 0x1);
        Marshal.FreeCoTaskMem(inBuf);
        if (r != 0) return null;
        var u = new StringBuilder(256); var d = new StringBuilder(256); var p = new StringBuilder(256);
        int ul = 256, dl = 256, pl = 256;
        bool ok = CredUnPackAuthenticationBuffer(0, outBuf, outSize, u, ref ul, d, ref dl, p, ref pl);
        CoTaskMemFree(outBuf);
        return ok ? p.ToString() : null;
    }
}
