using System;
using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;

public sealed class PhysicsProcessJob : IDisposable {
    private IntPtr handle;
    [StructLayout(LayoutKind.Sequential)] struct Basic {
        public long ProcessTime, JobTime; public uint Flags;
        public UIntPtr MinWorkingSet, MaxWorkingSet; public uint ActiveProcesses;
        public UIntPtr Affinity; public uint Priority, Scheduling;
    }
    [StructLayout(LayoutKind.Sequential)] struct Io { public ulong R,W,O,Rb,Wb,Ob; }
    [StructLayout(LayoutKind.Sequential)] struct Extended {
        public Basic Basic; public Io Io; public UIntPtr ProcessMemory,JobMemory,PeakProcessMemory,PeakJobMemory;
    }
    [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] struct Startup {
        public uint Size; public string Reserved,Desktop,Title;
        public uint X,Y,XSize,YSize,XChars,YChars,Fill,Flags;
        public ushort Show,Reserved2Size; public IntPtr Reserved2,Input,Output,Error;
    }
    [StructLayout(LayoutKind.Sequential)] struct Info {public IntPtr Process,Thread;public uint ProcessId,ThreadId;}
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern IntPtr CreateJobObject(IntPtr a,string name);
    [DllImport("kernel32.dll",SetLastError=true)] static extern bool SetInformationJobObject(IntPtr j,int c,ref Extended info,uint size);
    [DllImport("kernel32.dll",SetLastError=true)] static extern bool AssignProcessToJobObject(IntPtr j,IntPtr p);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern bool CreateProcessW(string app,StringBuilder command,IntPtr pa,IntPtr ta,bool inherit,uint flags,IntPtr env,string cwd,ref Startup startup,out Info info);
    [DllImport("kernel32.dll",SetLastError=true)] static extern uint ResumeThread(IntPtr thread);
    [DllImport("kernel32.dll")] static extern bool TerminateProcess(IntPtr p,uint code);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    public PhysicsProcessJob() {
        handle=CreateJobObject(IntPtr.Zero,null);
        if(handle==IntPtr.Zero)throw new Win32Exception();
        var info=new Extended();info.Basic.Flags=0x2000;
        if(!SetInformationJobObject(handle,9,ref info,(uint)Marshal.SizeOf(info))) {
            var error=Marshal.GetLastWin32Error();Dispose();throw new Win32Exception(error);
        }
    }
    public Process Start(string executable,string arguments,string cwd) {
        if(handle==IntPtr.Zero)throw new ObjectDisposedException("PhysicsProcessJob");
        var startup=new Startup();startup.Size=(uint)Marshal.SizeOf(startup);
        Info info;
        // Start suspended, assign to the job, then resume: no escaping descendants.
        if(!CreateProcessW(executable,new StringBuilder(Quote(executable)+" "+arguments),IntPtr.Zero,IntPtr.Zero,false,4,IntPtr.Zero,cwd,ref startup,out info))throw new Win32Exception();
        try {
            if(!AssignProcessToJobObject(handle,info.Process))throw new Win32Exception();
            var process=Process.GetProcessById((int)info.ProcessId);
            // Cache a managed handle before a short-lived process can exit.
            if(process.Handle==IntPtr.Zero)throw new Win32Exception();
            if(ResumeThread(info.Thread)==0xffffffff)throw new Win32Exception();
            return process;
        } catch {TerminateProcess(info.Process,1);throw;}
        finally {CloseHandle(info.Thread);CloseHandle(info.Process);}
    }
    public static string Quote(string value) {
        var b=new StringBuilder("\"");int slashes=0;
        foreach(char c in value) {
            if(c=='\\'){slashes++;continue;}
            if(c=='\"'){b.Append('\\',slashes*2+1);b.Append(c);slashes=0;continue;}
            b.Append('\\',slashes);slashes=0;b.Append(c);
        }
        b.Append('\\',slashes*2);b.Append('"');return b.ToString();
    }
    public void Dispose(){if(handle!=IntPtr.Zero){CloseHandle(handle);handle=IntPtr.Zero;}GC.SuppressFinalize(this);}
    ~PhysicsProcessJob(){Dispose();}
}
