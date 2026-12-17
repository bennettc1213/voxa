using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Globalization;

// The same PCM buffers are written to the WAV file and measured for the widget.
public sealed class VoxaCapture : IDisposable {
    [StructLayout(LayoutKind.Sequential, Pack=2)]
    struct WaveFormat {
        public ushort Format, Channels;
        public uint SampleRate, BytesPerSecond;
        public ushort BlockAlign, BitsPerSample, ExtraSize;
    }
    [StructLayout(LayoutKind.Sequential)]
    struct WaveHeader {
        public IntPtr Data;
        public uint BufferLength, BytesRecorded;
        public IntPtr User;
        public uint Flags, Loops;
        public IntPtr Next, Reserved;
    }
    [DllImport("winmm.dll")] static extern uint waveInOpen(out IntPtr device, uint id, ref WaveFormat format, IntPtr callback, IntPtr instance, uint flags);
    [DllImport("winmm.dll")] static extern uint waveInPrepareHeader(IntPtr device, IntPtr header, uint size);
    [DllImport("winmm.dll")] static extern uint waveInUnprepareHeader(IntPtr device, IntPtr header, uint size);
    [DllImport("winmm.dll")] static extern uint waveInAddBuffer(IntPtr device, IntPtr header, uint size);
    [DllImport("winmm.dll")] static extern uint waveInStart(IntPtr device);
    [DllImport("winmm.dll")] static extern uint waveInStop(IntPtr device);
    [DllImport("winmm.dll")] static extern uint waveInReset(IntPtr device);
    [DllImport("winmm.dll")] static extern uint waveInClose(IntPtr device);
    const int BufferSize = 1024, BufferCount = 8;
    readonly IntPtr[] headers = new IntPtr[BufferCount], buffers = new IntPtr[BufferCount];
    readonly byte[] pcm = new byte[BufferSize];
    readonly uint headerSize = (uint)Marshal.SizeOf(typeof(WaveHeader));
    IntPtr device;
    FileStream output;
    int nextBuffer;
    long byteCount;
    string file;
    public long LastPacket { get; private set; }
    public bool Active { get { return device != IntPtr.Zero; } }

    static void Check(uint code) {
        if(code != 0) throw new InvalidOperationException("Microphone capture failed (Windows code " + code + "). Check the selected microphone.");
    }
    public static double Rms(byte[] bytes, int count) {
        if(count < 2) return 0;
        double sum = 0;
        for(int i=0; i+1<count; i+=2) {
            short sample = (short)(bytes[i] | bytes[i+1]<<8);
            double value = sample / 32768.0;
            sum += value * value;
        }
        return Math.Sqrt(sum / (count/2));
    }
    public void Start(int id, string path) {
        if(Active) throw new InvalidOperationException("A recording is already active.");
        file = path; byteCount = 0; nextBuffer = 0;
        try {
            var format = new WaveFormat { Format=1, Channels=1, SampleRate=16000, BytesPerSecond=32000, BlockAlign=2, BitsPerSample=16 };
            Check(waveInOpen(out device, unchecked((uint)id), ref format, IntPtr.Zero, IntPtr.Zero, 0));
            output = new FileStream(path, FileMode.Create, FileAccess.Write, FileShare.Read);
            output.Write(new byte[44],0,44);
            for(int i=0; i<BufferCount; i++) {
                buffers[i] = Marshal.AllocHGlobal(BufferSize);
                headers[i] = Marshal.AllocHGlobal((int)headerSize);
                Marshal.StructureToPtr(new WaveHeader { Data=buffers[i], BufferLength=BufferSize },headers[i],false);
                Check(waveInPrepareHeader(device,headers[i],headerSize));
                Check(waveInAddBuffer(device,headers[i],headerSize));
            }
            LastPacket = Environment.TickCount & 0x7fffffff;
            Check(waveInStart(device));
        } catch { Dispose(); throw; }
    }
    public void Poll(bool requeue) {
        if(!Active) return;
        for(int processed=0; processed<BufferCount; processed++) {
            IntPtr pointer = headers[nextBuffer];
            var header = (WaveHeader)Marshal.PtrToStructure(pointer,typeof(WaveHeader));
            if((header.Flags & 1)==0) break;
            int length = (int)header.BytesRecorded;
            if(length>0) {
                Marshal.Copy(header.Data,pcm,0,length);
                output.Write(pcm,0,length); byteCount += length;
                LastPacket = Environment.TickCount & 0x7fffffff;
                if(requeue) Console.WriteLine("audio|" + Rms(pcm,length).ToString("F6",CultureInfo.InvariantCulture));
            }
            if(requeue) Check(waveInAddBuffer(device,pointer,headerSize));
            nextBuffer = (nextBuffer+1)%BufferCount;
        }
    }
    public void Finish(bool cancel) {
        if(!Active) return;
        try {
            Check(waveInStop(device)); Check(waveInReset(device)); Poll(false);
            if(!cancel) {
                output.Position=0;
                using(var writer=new BinaryWriter(output,System.Text.Encoding.UTF8,true)) {
                    writer.Write(System.Text.Encoding.ASCII.GetBytes("RIFF")); writer.Write((uint)(36+byteCount));
                    writer.Write(System.Text.Encoding.ASCII.GetBytes("WAVEfmt "));writer.Write(16u);
                    writer.Write((ushort)1);writer.Write((ushort)1);writer.Write(16000u);writer.Write(32000u);
                    writer.Write((ushort)2);writer.Write((ushort)16);
                    writer.Write(System.Text.Encoding.ASCII.GetBytes("data"));writer.Write((uint)byteCount);
                }
            }
        } finally { Dispose(); if(cancel && File.Exists(file)) File.Delete(file); }
    }
    public void Dispose() {
        if(device!=IntPtr.Zero) {
            waveInReset(device);
            for(int i=0;i<BufferCount;i++) {
                if(headers[i]!=IntPtr.Zero) { waveInUnprepareHeader(device,headers[i],headerSize); Marshal.FreeHGlobal(headers[i]); headers[i]=IntPtr.Zero; }
                if(buffers[i]!=IntPtr.Zero) { Marshal.FreeHGlobal(buffers[i]);buffers[i]=IntPtr.Zero; }
            }
            waveInClose(device); device=IntPtr.Zero;
        }
        if(output!=null) { output.Dispose();output=null; }
    }
}
