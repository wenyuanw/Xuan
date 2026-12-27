# Win32 test helpers. Messages are restricted to the selected Xuan process.
if (-not ('XuanNativeTests.Window' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
namespace XuanNativeTests {
public class Window {
    [DllImport("kernel32.dll")] static extern bool GetSystemTimes(out long idle, out long kernel, out long user);
    public static long[] CpuSample() {
        long idle,kernel,user;
        if(!GetSystemTimes(out idle,out kernel,out user)) throw new Exception("Cannot read CPU times");
        return new long[]{idle,kernel+user};
    }
    delegate bool EnumProc(IntPtr hwnd,IntPtr param);
    [StructLayout(LayoutKind.Sequential)]
    struct Rect { public int left,top,right,bottom; }
    [StructLayout(LayoutKind.Sequential)]
    struct Point { public int x,y; }
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h,ref Point p);
    [DllImport("user32.dll",EntryPoint="GetClassLongPtrW")] static extern IntPtr GetClassLongPtr(IntPtr hwnd,int index);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc fn,IntPtr lp);
    [DllImport("user32.dll")] static extern bool EnumDesktopWindows(IntPtr desktop,EnumProc fn,IntPtr lp);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h,StringBuilder buf,int length);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int w,int ht,uint flags);
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h,int cmd);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h,out Rect rect);
    [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern IntPtr SendMessageTimeout(IntPtr h,uint m,IntPtr wp,IntPtr lp,uint flags,uint ms,out IntPtr result);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern bool PostMessage(IntPtr h,uint m,IntPtr wp,IntPtr lp);
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr ctx);
    [DllImport("kernel32.dll")] static extern IntPtr GlobalAlloc(uint flags,UIntPtr size);
    [DllImport("kernel32.dll")] static extern IntPtr GlobalLock(IntPtr memory);
    [DllImport("kernel32.dll")] static extern bool GlobalUnlock(IntPtr memory);
    [DllImport("kernel32.dll")] static extern IntPtr GlobalFree(IntPtr memory);
    IntPtr hwnd;
    uint id;
    public Window(uint pid):this(pid,IntPtr.Zero) {}
    public Window(uint pid,IntPtr desktop) {
        id=pid;
        for(int i=0;i<100;i++) {
            EnumProc match=delegate(IntPtr h, IntPtr ignored){
                uint number;
                GetWindowThreadProcessId(h,out number);
                if(number!=pid) return true;
                var name=new StringBuilder(128);
                GetClassName(h,name,128);
                if(name.ToString()=="Xuan.NativePhotoBrowser" || name.ToString()=="Luma.NativePhotoBrowser"){hwnd=h;return false;}
                return true;
            };
            if(desktop==IntPtr.Zero) EnumWindows(match,IntPtr.Zero);
            else EnumDesktopWindows(desktop,match,IntPtr.Zero);
            if(hwnd!=IntPtr.Zero) return;
            Thread.Sleep(30);
        }
        throw new Exception("Xuan window not found");
    }
    void Check() {
        uint pid;
        if(GetWindowThreadProcessId(hwnd,out pid)==0 || pid!=id) throw new Exception("Test process exited");
    }
    public bool HasIcons() {
        Check();
        return GetClassLongPtr(hwnd,-14)!=IntPtr.Zero && GetClassLongPtr(hwnd,-34)!=IntPtr.Zero;
    }
    public long Handle { get {return hwnd.ToInt64();} }
    public bool OnCurrentDesktop() {
        Check();
        bool found=false;
        bool completed=EnumWindows(delegate(IntPtr h, IntPtr ignored) {
            found=h==hwnd;
            return !found;
        },IntPtr.Zero);
        if(!completed && !found) throw new Exception("Cannot verify desktop isolation");
        return found;
    }
    public void ShowBehind() {
        Check();
        SetWindowPos(hwnd,(IntPtr)1,0,0,0,0,0x53);
    }
    public double Scale {get {Check();return GetDpiForWindow(hwnd)/96.0;}}
    public string Size() {
        Check();var old=SetThreadDpiAwarenessContext((IntPtr)(-4));
        Rect rect;
        GetClientRect(hwnd,out rect);
        SetThreadDpiAwarenessContext(old);
        return rect.right+" x "+rect.bottom+" scale="+Scale+" visible="+IsWindowVisible(hwnd);
    }
    public void Resize(int w,int h) {
        Check();var old=SetThreadDpiAwarenessContext((IntPtr)(-4));
        SetWindowPos(hwnd,(IntPtr)1,0,0,(int)(w*Scale),(int)(h*Scale),0x12);
        SetThreadDpiAwarenessContext(old);
    }
    public long Send(uint msg,int wp,int lp) {
        Check();IntPtr result;
        if(SendMessageTimeout(hwnd,msg,(IntPtr)wp,(IntPtr)lp,2,5000,out result)==IntPtr.Zero)
            throw new Exception("Window failed to respond");
        return result.ToInt64();
    }
    public void Key(int code){Send(0x100,code,1);Send(0x101,code,unchecked((int)0xc0000001));}
    [DllImport("winmm.dll")] static extern uint timeBeginPeriod(uint period);
    [DllImport("winmm.dll")] static extern uint timeEndPeriod(uint period);
    // Fixed-rate posts do not slow down in response to the UI thread. Time
    // through observation of the flushed CSV, including queueing + polling.
    public double[] Stream(string log,int[] route,int hz,bool backtrack) {
        return Stream(log,route,hz,backtrack,false);
    }
    public double[] Stream(string log,int[] route,int hz,bool backtrack,bool sideButtons) {
        Check();
        int count=route.Length-1;
        bool reverse=route[0]>route[1];
        for(int i=0;i<count;i++) {
            int step=route[i+1]-route[i];
            if(Math.Abs(step)!=1 || (!backtrack && (step<0)!=reverse))
                throw new ArgumentException("Invalid paging route");
        }
        var ticks=System.Diagnostics.Stopwatch.Frequency/1000.0;
        double period=1000.0/hz;
        // Keep legacy observation times in the first two columns. Modern
        // builds also log the QPC timestamp at D2D submission. This third
        // series is independent of the time taken to write/read the CSV.
        double[] result=new double[count*3];
        for(int j=0;j<result.Length;j++) result[j]=-1;
        byte[] bytes=new byte[8192];
        string tail="";
        using(var file=new System.IO.FileStream(log,System.IO.FileMode.Open,System.IO.FileAccess.Read,System.IO.FileShare.ReadWrite,1)) {
            file.Seek(0,System.IO.SeekOrigin.End);
            bool high=timeBeginPeriod(1)==0;
            try {
                int sent=0;
                double next=0;
                long start=System.Diagnostics.Stopwatch.GetTimestamp();
                while(sent<count || (System.Diagnostics.Stopwatch.GetTimestamp()-start)/ticks<next+250) {
                    double now=(System.Diagnostics.Stopwatch.GetTimestamp()-start)/ticks;
                    if(sent<count && now>=next) {
                        Check();
                        bool left=route[sent+1]<route[sent];
                        result[2*sent]=(System.Diagnostics.Stopwatch.GetTimestamp()-start)/ticks;
                        if(sideButtons) {
                            // WM_XBUTTONDOWN / UP. Exercise the native side buttons
                            // independently of the keyboard's modifier state.
                            int button=(left ? 1 : 2)<<16;
                            if(!PostMessage(hwnd,0x020b,(IntPtr)(button|(left ? 32 : 64)),IntPtr.Zero) ||
                               !PostMessage(hwnd,0x020c,(IntPtr)button,IntPtr.Zero))
                                throw new Exception("Mouse input delivery failed");
                        } else {
                            int code=left ? 37 : 39;
                            if(!PostMessage(hwnd,0x100,(IntPtr)code,(IntPtr)1) ||
                               !PostMessage(hwnd,0x101,(IntPtr)code,(IntPtr)unchecked((int)0xc0000001)))
                                throw new Exception("Key input delivery failed");
                        }
                        sent++;
                        next=Math.Max(next+period,now+period*0.8);
                    }
                    int n=file.Read(bytes,0,bytes.Length);
                    if(n>0) {
                        double seen=(System.Diagnostics.Stopwatch.GetTimestamp()-start)/ticks;
                        string[] rows=(tail+Encoding.ASCII.GetString(bytes,0,n)).Split('\n');
                        tail=rows[rows.Length-1];
                        for(int i=0;i<rows.Length-1;i++){
                            var fields=rows[i].Split(',');
                            int id;
                            if(fields.Length<4 || !Int32.TryParse(fields[0],out id)) continue;
                            // A target can occur several times on the 12/4 route.
                            // Never credit a later revisit to an earlier missed key.
                            int j=backtrack ? sent-1 : (reverse ? route[1]-id : id-route[1]);
                            long stamp;
                            if(fields.Length>=8 && long.TryParse(fields[7],out stamp) && stamp>=start) {
                                double submitted=(stamp-start)/ticks;
                                int at=j;
                                // Attribute repeat visits to the most recent
                                // request at submit time, never at log time.
                                if(backtrack) while(at>=0 && result[2*at]>submitted) at--;
                                if(at>=0 && at<sent && route[at+1]==id && submitted>=result[2*at] && submitted<=seen && result[2*count+at]<0)
                                    result[2*count+at]=submitted;
                            }
                            if(backtrack && (j<0 || route[j+1]!=id)) continue;
                            if(j>=0 && j<sent && result[2*j+1]<0) result[2*j+1]=seen;
                        }
                    }
                    Thread.Sleep(1);
                }
            } finally {
                if(high) timeEndPeriod(1);
            }
        }
        return result;
    }
    public void Inspect(double x,double y,bool down) {
        var old=SetThreadDpiAwarenessContext((IntPtr)(-4));
        try {
            int lp=((int)(y*Scale)<<16)+(int)(x*Scale);
            Send(down?0x204u:0x205u,down?2:0,lp);
        } finally { SetThreadDpiAwarenessContext(old); }
    }
    public void Click(double x,double y) { Click(x,y,0); }
    public void Click(double x,double y,int modifiers) {
        var old=SetThreadDpiAwarenessContext((IntPtr)(-4));
        try {
            int lp=((int)(y*Scale)<<16)+(int)(x*Scale);
            Send(0x200,modifiers,lp);Send(0x201,1|modifiers,lp);Send(0x202,modifiers,lp);
        } finally { SetThreadDpiAwarenessContext(old); }
    }
    public void Hold(double x,double y,int ms) {
        var old=SetThreadDpiAwarenessContext((IntPtr)(-4));
        try {
            int lp=((int)(y*Scale)<<16)+(int)(x*Scale);
            Send(0x200,0,lp);
            Thread.Sleep(80); // Let a button that appears on hover paint first.
            Send(0x201,1,lp);
            try { Thread.Sleep(ms); }
            finally { Send(0x202,0,lp); }
        } finally { SetThreadDpiAwarenessContext(old); }
    }
    public void Wheel(double x,double y,int delta) {
        var old=SetThreadDpiAwarenessContext((IntPtr)(-4));
        try {
            Point p=new Point {x=(int)(x*Scale),y=(int)(y*Scale)};
            if(!ClientToScreen(hwnd,ref p)) throw new Exception("Cannot locate wheel target");
            Send(0x20a,delta<<16,(p.y<<16)|(p.x&0xffff));
        } finally { SetThreadDpiAwarenessContext(old); }
    }
    public void Drag(double x1,double y1,double x2,double y2,int modifiers) {
        var old=SetThreadDpiAwarenessContext((IntPtr)(-4));
        try {
            int start=((int)(y1*Scale)<<16)+(int)(x1*Scale);
            int end=((int)(y2*Scale)<<16)+(int)(x2*Scale);
            Send(0x200,modifiers,start);Send(0x201,1|modifiers,start);
            Send(0x200,1|modifiers,end);Send(0x202,modifiers,end);
        } finally { SetThreadDpiAwarenessContext(old); }
    }
    // The receiving window takes ownership of the DROPFILES block.
    public void DropDirectories(string[] paths) {
        Check();
        byte[] data=Encoding.Unicode.GetBytes(String.Join("\0", paths)+"\0\0");
        var memory=GlobalAlloc(0x42,(UIntPtr)(data.Length+20));
        if(memory==IntPtr.Zero) throw new OutOfMemoryException();
        var buffer=GlobalLock(memory);
        if(buffer==IntPtr.Zero) {GlobalFree(memory);throw new OutOfMemoryException();}
        Marshal.WriteInt32(buffer,0,20);
        Marshal.WriteInt32(buffer,16,1);
        Marshal.Copy(data,0,IntPtr.Add(buffer,20),data.Length);
        GlobalUnlock(memory);
        if(!PostMessage(hwnd,0x233,memory,IntPtr.Zero)){
            GlobalFree(memory);throw new Exception("Drop failed");
        }
    }
    public void Close(){Check();PostMessage(hwnd,0x10,IntPtr.Zero,IntPtr.Zero);}
}
}
'@
}
