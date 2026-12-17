using System;
using System.IO;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading;
using System.Web.Script.Serialization;
using System.Windows.Forms;
using Microsoft.Win32;

public sealed class WidgetPosition {
    public string edge = "right";
    public double offset = .5;
    public string display = "";
}
public sealed class WidgetMessage {
    public string type, state, shortcut, edge, message;
    public double level;
}
public sealed class VoxaWidget : Form {
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("shcore.dll")] static extern int GetDpiForMonitor(IntPtr monitor, int type, out uint x, out uint y);
    [DllImport("user32.dll")] static extern IntPtr MonitorFromPoint(Point point, uint flags);
    readonly System.Windows.Forms.Timer frame = new System.Windows.Forms.Timer();
    readonly JavaScriptSerializer json = new JavaScriptSerializer();
    readonly Stopwatch clock = Stopwatch.StartNew();
    readonly string positionFile;
    readonly float[] levels = new float[11];
    readonly ToolTip tooltip = new ToolTip();
    WidgetPosition position;
    Font labelFont = new Font("Segoe UI",12,FontStyle.Regular,GraphicsUnit.Pixel);
    string state = "idle", shortcut = "Talk key", error = "";
    bool hovered, suppressHover, pressed, dragging, closing;
    Point dragOrigin;
    long leaveAt, errorUntil, transitionAt, lastAudio;
    SizeF sizeFrom, sizeTarget, logicalSize;
    double smoothed, latestRms;
    float scale = 1;
    Rectangle cancelArea, confirmArea, micArea;
    bool captureMissing;
    string pressedAction;
    public string State { get { return state; } }
    public WidgetPosition Position { get { return position; } }
    public float[] Levels { get { return (float[])levels.Clone(); } }
    public string Shortcut { get { return shortcut; } }

    public VoxaWidget(string directory) {
        positionFile=Path.Combine(directory,"widget-position.json");
        position=LoadPosition(positionFile);
        FormBorderStyle=FormBorderStyle.None; ShowInTaskbar=false; TopMost=true;
        StartPosition=FormStartPosition.Manual; AutoScaleMode=AutoScaleMode.None;
        BackColor=Color.FromArgb(35,37,40); Opacity=.96; Text="Voxa widget";
        AccessibleName="Voxa dictation widget";
        SetStyle(ControlStyles.UserPaint|ControlStyles.AllPaintingInWmPaint|ControlStyles.OptimizedDoubleBuffer,true);
        logicalSize=TargetSize();sizeTarget=logicalSize;sizeFrom=logicalSize;
        UpdateMonitor(); Place();
        frame.Interval=33; frame.Tick+=Tick;
        SystemEvents.DisplaySettingsChanged+=DisplayChanged;
        SystemEvents.UserPreferenceChanged+=PreferencesChanged;
        tooltip.SetToolTip(this,"Drag to dock on the left, right, or bottom edge.");
    }
    protected override bool ShowWithoutActivation { get { return true; } }
    protected override CreateParams CreateParams {
        get { var value=base.CreateParams;value.ExStyle|=0x08000000|0x80;return value; }
    }
    protected override void WndProc(ref Message message) {
        if(message.Msg==0x21) { message.Result=(IntPtr)3;return; }
        if(message.Msg==0x02E0) {
            UpdateMonitor();Place();Invalidate();return;
        }
        base.WndProc(ref message);
    }
    public static double Normalize(double rms) {
        if(double.IsNaN(rms)||double.IsInfinity(rms)||rms<=.003) return 0;
        return Math.Min(1,Math.Max(0,(20*Math.Log10(rms)+50)/40));
    }
    public static WidgetPosition LoadPosition(string path) {
        try {
            var value=new JavaScriptSerializer().Deserialize<WidgetPosition>(File.ReadAllText(path));
            if(value==null) return new WidgetPosition();
            if(value.edge!="left"&&value.edge!="right"&&value.edge!="bottom")value.edge="right";
            if(double.IsNaN(value.offset)||double.IsInfinity(value.offset))value.offset=.5;
            value.offset=Math.Max(0,Math.Min(1,value.offset));
            return value;
        }catch{return new WidgetPosition();}
    }
    public static Rectangle DockBounds(Rectangle area, Size size, string edge, double offset, int gap) {
        int width=Math.Min(size.Width,Math.Max(1,area.Width-2*gap));
        int height=Math.Min(size.Height,Math.Max(1,area.Height-2*gap));
        int x=area.Left+gap+(int)Math.Round((area.Width-width-2*gap)*offset);
        int y=area.Top+gap+(int)Math.Round((area.Height-height-2*gap)*offset);
        if(edge=="left")x=area.Left+gap;
        else if(edge=="right")x=area.Right-width-gap;
        else y=area.Bottom-height-gap;
        return new Rectangle(x,y,width,height);
    }
    Screen SelectedScreen() {
        foreach(var screen in Screen.AllScreens) if(screen.DeviceName==position.display)return screen;
        return Screen.PrimaryScreen;
    }
    void UpdateMonitor() {
        var area=SelectedScreen().Bounds;
        uint x,y;
        try {
            if(GetDpiForMonitor(MonitorFromPoint(new Point(area.Left+area.Width/2,area.Top+area.Height/2),2),0,out x,out y)==0)scale=x/96f;
        }catch{scale=1;}
        labelFont.Dispose();labelFont=new Font("Segoe UI",12*scale,FontStyle.Regular,GraphicsUnit.Pixel);
    }
    SizeF TargetSize() {
        if(state=="error") {
            int width=TextRenderer.MeasureText(error,labelFont,Size.Empty,TextFormatFlags.NoPadding).Width;
            return new SizeF(Math.Max(128,width/scale+32),36);
        }
        if(state=="rec"||state=="busy")return position.edge=="bottom"?new SizeF(116,32):new SizeF(32,116);
        if(hovered&&!suppressHover) {
            int textWidth=TextRenderer.MeasureText(shortcut,labelFont,Size.Empty,TextFormatFlags.NoPadding).Width;
            return new SizeF(Math.Max(112,textWidth/scale+48),36);
        }
        return position.edge=="bottom"?new SizeF(40,8):new SizeF(8,40);
    }
    void Transition() {
        sizeFrom=logicalSize;sizeTarget=TargetSize();transitionAt=clock.ElapsedMilliseconds;
        if(!SystemInformation.IsMenuAnimationEnabled) { logicalSize=sizeTarget;Place(); }
        frame.Start();Invalidate();
    }
    bool IsAnimating { get { return Math.Abs(logicalSize.Width-sizeTarget.Width)>.1 || Math.Abs(logicalSize.Height-sizeTarget.Height)>.1; } }
    void Place() {
        var area=SelectedScreen().WorkingArea;
        Bounds=DockBounds(area,new Size((int)Math.Round(logicalSize.Width*scale),(int)Math.Round(logicalSize.Height*scale)),position.edge,position.offset,(int)Math.Ceiling(4*scale));
        using(var path=RoundPath(new RectangleF(0,0,Width,Height),Math.Min(Width,Height)/2f)) {
            Region old=Region;Region=new Region(path);if(old!=null)old.Dispose();
        }
    }
    public static GraphicsPath RoundPath(RectangleF rect,float radius) {
        var path=new GraphicsPath();float diameter=Math.Max(1,Math.Min(radius*2,Math.Min(rect.Width,rect.Height)));
        path.AddArc(rect.Left,rect.Top,diameter,diameter,180,90);
        path.AddArc(rect.Right-diameter,rect.Top,diameter,diameter,270,90);
        path.AddArc(rect.Right-diameter,rect.Bottom-diameter,diameter,diameter,0,90);
        path.AddArc(rect.Left,rect.Bottom-diameter,diameter,diameter,90,90);path.CloseFigure();return path;
    }
    public void Receive(WidgetMessage message) {
        if(message==null)return;
        if(message.type=="audio") {
            if(state!="rec")return;
            latestRms=message.level;lastAudio=clock.ElapsedMilliseconds;captureMissing=false;return;
        }
        if(message.type=="shortcut") {
            shortcut=String.IsNullOrWhiteSpace(message.shortcut)?"Talk key":message.shortcut;
            if(hovered)Transition();return;
        }
        if(message.type=="dock") {
            if(message.edge!="left"&&message.edge!="right"&&message.edge!="bottom")return;
            position.edge=message.edge;position.offset=.5;SavePosition();Transition();return;
        }
        if(message.type!="state")return;
        string next=message.state;
        if(next!="idle"&&next!="rec"&&next!="busy"&&next!="error")return;
        if(next==state&&next!="error")return;
        string previous=state;state=next;
        if(next=="rec") {
            smoothed=latestRms=0;Array.Clear(levels,0,levels.Length);
            lastAudio=clock.ElapsedMilliseconds;captureMissing=false;suppressHover=false;
        }
        if(next=="idle"&&previous!="idle") { hovered=false;suppressHover=true; }
        if(next=="error") {
            error=String.IsNullOrWhiteSpace(message.message)?"Dictation failed. Try again.":message.message;
            errorUntil=clock.ElapsedMilliseconds+2600;
        }
        tooltip.SetToolTip(this,next=="rec"?"Cancel · microphone level · confirm":next=="error"?error:"Drag to dock. Click the microphone to dictate.");
        Transition();
    }
    void Tick(object sender,EventArgs args) {
        long now=clock.ElapsedMilliseconds;
        if(leaveAt>0&&now>=leaveAt&&!dragging&&!Bounds.Contains(Cursor.Position)) {
            leaveAt=0;hovered=false;suppressHover=false;Transition();
        }
        if(state=="error"&&now>=errorUntil)Receive(new WidgetMessage {type="state",state="idle"});
        if(IsAnimating) {
            double progress=Math.Min(1,(now-transitionAt)/180.0);
            double eased=1-Math.Pow(1-progress,3);
            logicalSize=new SizeF((float)(sizeFrom.Width+(sizeTarget.Width-sizeFrom.Width)*eased),(float)(sizeFrom.Height+(sizeTarget.Height-sizeFrom.Height)*eased));
            if(progress>=1)logicalSize=sizeTarget;
            Place();Invalidate();
        }
        if(state=="rec") {
            captureMissing=now-lastAudio>1800;
            double target=captureMissing?0:Normalize(latestRms);
            smoothed+=(target-smoothed)*(target>smoothed?.65:.22);
            for(int i=0;i<levels.Length-1;i++)levels[i]=levels[i+1];
            levels[levels.Length-1]=(float)smoothed;
            Invalidate();
        }else if(state=="busy")Invalidate();
        if(!IsAnimating&&state!="rec"&&state!="busy"&&state!="error"&&leaveAt==0)frame.Stop();
    }
    protected override void OnMouseEnter(EventArgs args) {
        base.OnMouseEnter(args);leaveAt=0;
        if(!suppressHover) { hovered=true;Transition(); }
    }
    protected override void OnMouseLeave(EventArgs args) {
        base.OnMouseLeave(args);leaveAt=clock.ElapsedMilliseconds+180;frame.Start();
    }
    string ActionAt(Point point) {
        if(state=="rec") {
            if(cancelArea.Contains(point))return "cancel";
            if(confirmArea.Contains(point))return "confirm";
        }
        if(state=="idle"&&hovered&&micArea.Contains(point))return "toggle";
        return null;
    }
    protected override void OnMouseDown(MouseEventArgs e) {
        base.OnMouseDown(e);
        if(e.Button!=MouseButtons.Left)return;
        pressed=true;dragOrigin=Cursor.Position;pressedAction=ActionAt(e.Location);Capture=true;
    }
    protected override void OnMouseMove(MouseEventArgs e) {
        base.OnMouseMove(e);
        if(!pressed)return;
        Point point=Cursor.Position;
        if(!dragging&&Math.Abs(point.X-dragOrigin.X)+Math.Abs(point.Y-dragOrigin.Y)<6*scale)return;
        dragging=true;pressedAction=null;
        Screen screen=Screen.FromPoint(point);Rectangle area=screen.WorkingArea;
        position.display=screen.DeviceName;
        int left=Math.Abs(point.X-area.Left),right=Math.Abs(point.X-area.Right),bottom=Math.Abs(point.Y-area.Bottom);
        string previousEdge=position.edge;
        position.edge=bottom<=Math.Min(left,right)?"bottom":left<right?"left":"right";
        position.offset=position.edge=="bottom"?(point.X-area.Left)/(double)area.Width:(point.Y-area.Top)/(double)area.Height;
        position.offset=Math.Max(0,Math.Min(1,position.offset));
        UpdateMonitor();
        if(position.edge!=previousEdge)Transition();
        Place();Invalidate();
    }
    protected override void OnMouseUp(MouseEventArgs e) {
        base.OnMouseUp(e);
        if(e.Button!=MouseButtons.Left||!pressed)return;
        pressed=false;Capture=false;
        if(dragging) { dragging=false;SavePosition();return; }
        string action=ActionAt(e.Location);
        if(action!=null&&action==pressedAction) {
            Emit(new {type="action",action=action});
            if(action=="cancel"||action=="confirm")Receive(new WidgetMessage {type="state",state="busy"});
        }
        pressedAction=null;
    }
    public void SavePosition() {
        try {
            string temporary=positionFile+".tmp";File.WriteAllText(temporary,json.Serialize(position));
            if(File.Exists(positionFile))File.Replace(temporary,positionFile,null);
            else File.Move(temporary,positionFile);
            Emit(new {type="position",edge=position.edge});
        }catch(Exception exception) {
            Console.Error.WriteLine("Could not save widget position: "+exception.Message);
            Receive(new WidgetMessage {type="state",state="error",message="Position could not be saved."});
        }
    }
    void Emit(object value) {Console.WriteLine(json.Serialize(value));Console.Out.Flush();}
    protected override void OnPaint(PaintEventArgs e) {
        base.OnPaint(e);DrawWidget(e.Graphics);
    }
    public void DrawWidget(Graphics graphics) {
        graphics.SmoothingMode=SmoothingMode.AntiAlias;
        using(var border=new Pen(Color.FromArgb(200,204,209),Math.Max(1,scale)))
        using(var outline=RoundPath(new RectangleF(scale/2,scale/2,Width-scale,Height-scale),Math.Min(Width,Height)/2f))
            graphics.DrawPath(border,outline);
        cancelArea=confirmArea=micArea=Rectangle.Empty;
        if((state=="idle"&&(!hovered||suppressHover)) || IsAnimating || Width<24*scale || Height<24*scale) {
            using(var pen=new Pen(Color.FromArgb(197,201,206),Math.Max(1.5f,2*scale))) {
                pen.StartCap=pen.EndCap=LineCap.Round;
                if(Width>Height)graphics.DrawLine(pen,12*scale,Height/2f,Width-12*scale,Height/2f);
                else graphics.DrawLine(pen,Width/2f,12*scale,Width/2f,Height-12*scale);
            }
            return;
        }
        using(var pen=new Pen(Color.FromArgb(225,229,232),1.6f*scale)) {
            pen.StartCap=pen.EndCap=LineCap.Round;pen.LineJoin=LineJoin.Round;
            if(state=="error") {
                TextRenderer.DrawText(graphics,error,labelFont,new Rectangle((int)(12*scale),0,Width-(int)(24*scale),Height),Color.FromArgb(255,196,163),TextFormatFlags.VerticalCenter|TextFormatFlags.NoPadding|TextFormatFlags.SingleLine);
                return;
            }
            if(state=="idle") {
                micArea=new Rectangle(0,0,(int)(34*scale),Height);
                float x=17*scale,y=Height/2f;
                graphics.DrawLine(pen,x,y-6*scale,x,y+scale);
                graphics.DrawArc(pen,x-5*scale,y-4*scale,10*scale,10*scale,0,180);
                graphics.DrawLine(pen,x,y+6*scale,x,y+9*scale);
                TextRenderer.DrawText(graphics,shortcut,labelFont,new Rectangle((int)(34*scale),0,Width-(int)(42*scale),Height),Color.Gainsboro,TextFormatFlags.VerticalCenter|TextFormatFlags.NoPadding|TextFormatFlags.SingleLine);
                return;
            }
            bool horizontal=position.edge=="bottom";
            if(state=="busy") {
                float x=Width/2f,y=Height/2f;
                float angle=SystemInformation.IsMenuAnimationEnabled?(clock.ElapsedMilliseconds%1000)*.36f:0;
                graphics.DrawArc(pen,x-5*scale,y-5*scale,10*scale,10*scale,angle,250);
                return;
            }
            int control=(int)(28*scale);
            cancelArea=horizontal?new Rectangle(0,0,control,Height):new Rectangle(0,0,Width,control);
            confirmArea=horizontal?new Rectangle(Width-control,0,control,Height):new Rectangle(0,Height-control,Width,control);
            float cx=cancelArea.Left+cancelArea.Width/2f,cy=cancelArea.Top+cancelArea.Height/2f;
            graphics.DrawLine(pen,cx-3*scale,cy-3*scale,cx+3*scale,cy+3*scale);
            graphics.DrawLine(pen,cx+3*scale,cy-3*scale,cx-3*scale,cy+3*scale);
            cx=confirmArea.Left+confirmArea.Width/2f;cy=confirmArea.Top+confirmArea.Height/2f;
            graphics.DrawLines(pen,new[]{new PointF(cx-4*scale,cy),new PointF(cx-scale,cy+3*scale),new PointF(cx+4*scale,cy-3*scale)});
            if(captureMissing) {
                using(var warning=new Pen(Color.FromArgb(239,180,112),2*scale)) {
                    graphics.DrawLine(warning,Width/2f,Height/2f-4*scale,Width/2f,Height/2f+scale);
                    graphics.DrawEllipse(warning,Width/2f-.5f*scale,Height/2f+4*scale,scale,scale);
                }
                return;
            }
            float spacing=5*scale;
            for(int i=0;i<levels.Length;i++) {
                float along=(horizontal?Width:Height)/2f+(i-(levels.Length-1)/2f)*spacing;
                float amplitude=(.7f+levels[i]*7)*scale;
                if(horizontal)graphics.DrawLine(pen,along,Height/2f-amplitude,along,Height/2f+amplitude);
                else graphics.DrawLine(pen,Width/2f-amplitude,along,Width/2f+amplitude,along);
            }
        }
    }
    void DisplayChanged(object sender,EventArgs args) {Post(delegate {UpdateMonitor();Place();Transition();});}
    void PreferencesChanged(object sender,UserPreferenceChangedEventArgs args) {Post(delegate {Transition();});}
    void Post(Action action) {
        if(closing||IsDisposed||!IsHandleCreated)return;
        try{BeginInvoke(action);}catch(InvalidOperationException){}
    }
    protected override void OnShown(EventArgs args) {
        base.OnShown(args);
        Emit(new {type="ready",edge=position.edge});
        var input=new Thread(delegate() {
            string line;
            while((line=Console.ReadLine())!=null) {
                try {var message=new JavaScriptSerializer().Deserialize<WidgetMessage>(line);Post(delegate {Receive(message);});}
                catch(Exception exception){Console.Error.WriteLine("Invalid widget message: "+exception.Message);}
            }
            Post(delegate {Close();});
        });
        input.IsBackground=true;input.Start();
    }
    protected override void Dispose(bool disposing) {
        closing=true;
        if(disposing) {
            SystemEvents.DisplaySettingsChanged-=DisplayChanged;SystemEvents.UserPreferenceChanged-=PreferencesChanged;
            frame.Dispose();tooltip.Dispose();labelFont.Dispose();
        }
        base.Dispose(disposing);
    }
    public static void Run(string directory) {
        try{SetThreadDpiAwarenessContext(new IntPtr(-4));}catch{}
        Application.EnableVisualStyles();
        using(var widget=new VoxaWidget(directory))Application.Run(widget);
    }
}
