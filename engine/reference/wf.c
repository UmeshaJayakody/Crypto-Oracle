// Walk-forward audit for a crypto direction / range forecaster.
// All features are known at the daily close of day d. Labels look h days ahead.
// Training rows are purged: a row is usable only if its label ended before the test block starts.
// Hyper-parameters were fixed once up front and never tuned on these results.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#include <stdint.h>


#define NC 12
#define BASE 17395              /* 2017-08-17 in epoch days */
#define MAXD 3420
#define K 39
#define NB 33                   /* bin 0 = missing, 1..32 quantile bins */
static const char *SYM[NC]={"BTCUSDT","ETHUSDT","BNBUSDT","SOLUSDT","XRPUSDT","DOGEUSDT","ADAUSDT","AVAXUSDT","DOTUSDT","LINKUSDT","LTCUSDT","TRXUSDT"};
static double O[NC][MAXD],H[NC][MAXD],L[NC][MAXD],C[NC][MAXD],QV[NC][MAXD],VB[NC][MAXD],TB[NC][MAXD],FU[NC][MAXD],FG[MAXD];
static double LR[NC][MAXD],GK[NC][MAXD];
static int first[NC],ND;

typedef struct{int c,d;float x[K];}Row;
static Row *R;static int NR;

static void load(void){
  for(int c=0;c<NC;c++)for(int d=0;d<MAXD;d++){O[c][d]=H[c][d]=L[c][d]=C[c][d]=QV[c][d]=VB[c][d]=TB[c][d]=FU[c][d]=LR[c][d]=GK[c][d]=NAN;}
  for(int d=0;d<MAXD;d++)FG[d]=NAN;
  char fn[256],ln[1024];ND=0;
  for(int c=0;c<NC;c++){
    sprintf(fn,"data/%s.csv",SYM[c]);FILE*f=fopen(fn,"r");if(!f){puts(fn);exit(1);}
    first[c]=-1;
    while(fgets(ln,sizeof ln,f)){
      double v[12]={0};char*p=ln;for(int i=0;i<11;i++){v[i]=strtod(p,&p);if(*p==',')p++;}
      int d=(int)(v[0]/86400000.0)-BASE;if(d<0||d>=MAXD)continue;
      O[c][d]=v[1];H[c][d]=v[2];L[c][d]=v[3];C[c][d]=v[4];VB[c][d]=v[5];QV[c][d]=v[7];TB[c][d]=v[9];
      if(first[c]<0)first[c]=d;if(d+1>ND)ND=d+1;
    }fclose(f);
    sprintf(fn,"data/%s_funding.csv",SYM[c]);f=fopen(fn,"r");
    static double s[MAXD];static int n[MAXD];memset(s,0,sizeof s);memset(n,0,sizeof n);
    while(f&&fgets(ln,sizeof ln,f)){char*p=ln;double t=strtod(p,&p);p++;double r=strtod(p,&p);int d=(int)(t/86400000.0)-BASE;if(d>=0&&d<MAXD){s[d]+=r;n[d]++;}}
    if(f)fclose(f);for(int d=0;d<MAXD;d++)if(n[d])FU[c][d]=s[d]/n[d]*1e4;
  }
  ND--;                                                  /* drop today's unfinished candle */
  FILE*f=fopen("data/fng.csv","r");while(f&&fgets(ln,sizeof ln,f)){char*p=ln;double t=strtod(p,&p);p++;double v=strtod(p,&p);int d=(int)(t/86400.0)-BASE;if(d>=0&&d<MAXD)FG[d]=v;}fclose(f);
  for(int c=0;c<NC;c++)for(int d=first[c];d<ND;d++){
    if(d>first[c])LR[c][d]=log(C[c][d]/C[c][d-1]);
    double hl=log(H[c][d]/L[c][d]),co=log(C[c][d]/O[c][d]);GK[c][d]=0.5*hl*hl-(2*log(2)-1)*co*co;if(GK[c][d]<1e-7)GK[c][d]=1e-7;
  }
}
static double mean(const double*a,int d,int n){double s=0;int k=0;for(int i=0;i<n;i++){double v=a[d-i];if(!isnan(v)){s+=v;k++;}}return k?s/k:NAN;}
static double sd(const double*a,int d,int n){double m=mean(a,d,n),s=0;int k=0;for(int i=0;i<n;i++){double v=a[d-i];if(!isnan(v)){s+=(v-m)*(v-m);k++;}}return k>1?sqrt(s/(k-1)):NAN;}
static double ret(int c,int d,int k){return d-k<first[c]?NAN:log(C[c][d]/C[c][d-k]);}

static void build(void){
  R=malloc(sizeof(Row)*NC*MAXD);NR=0;
  static double M1[MAXD],M7[MAXD],M30[MAXD];
  for(int d=0;d<ND;d++){double a=0,b=0,e=0;int na=0,nb=0,ne=0;for(int c=0;c<NC;c++){if(first[c]<0||d<first[c]+1)continue;double v=ret(c,d,1);if(!isnan(v)){a+=v;na++;}v=ret(c,d,7);if(!isnan(v)){b+=v;nb++;}v=ret(c,d,30);if(!isnan(v)){e+=v;ne++;}}M1[d]=na?a/na:NAN;M7[d]=nb?b/nb:NAN;M30[d]=ne?e/ne:NAN;}
  for(int d=0;d<ND;d++)for(int c=0;c<NC;c++){
    if(d<first[c]+60)continue;
    double s=sd(LR[c],d,30),s7=sd(LR[c],d,7);if(!(s>0))continue;
    double bs=d>=first[0]+31?sd(LR[0],d,30):NAN,bs7=d>=first[0]+8?sd(LR[0],d,7):NAN;
    Row*r=&R[NR++];r->c=c;r->d=d;int k=0;
    #define F(v) r->x[k++]=(float)(v)
    int lag[8]={1,2,3,5,7,14,30,60};for(int i=0;i<8;i++)F(ret(c,d,lag[i])/(s*sqrt(lag[i])));
    F(s7/s-1);F(log(s));F(sqrt(mean(GK[c],d,7))/s);
    F(log(QV[c][d]/mean(QV[c],d,30)));F(log(mean(QV[c],d,7)/mean(QV[c],d,30)));
    double ti=0,t7=0,t30=0;for(int i=0;i<30;i++){double v=2*TB[c][d-i]/VB[c][d-i]-1;if(i==0)ti=v;if(i<7)t7+=v/7;t30+=v/30;}F((ti-t30)*10);F((t7-t30)*10);
    double up=0,dn=0;for(int i=0;i<14;i++){double v=LR[c][d-i];if(v>0)up+=v;else dn-=v;}F(up/(up+dn+1e-12)-.5);
    int ma[3]={20,50,200};for(int i=0;i<3;i++){int n=ma[i];if(d-n<first[c])n=d-first[c];F(log(C[c][d]/mean(C[c],d,n))/(s*sqrt(n)));}
    double hi=0,lo=1e18,h90=0;for(int i=0;i<90&&d-i>=first[c];i++){if(i<30){if(H[c][d-i]>hi)hi=H[c][d-i];if(L[c][d-i]<lo)lo=L[c][d-i];}if(H[c][d-i]>h90)h90=H[c][d-i];}
    F((C[c][d]-lo)/(hi-lo+1e-12)-.5);F(log(C[c][d]/h90)/(s*9.5));F((C[c][d]-L[c][d])/(H[c][d]-L[c][d]+1e-12)-.5);
    F(ret(0,d,1)/bs);F(ret(0,d,7)/(bs*2.65));F(ret(0,d,30)/(bs*5.48));F(bs7/bs-1);
    F(M1[d]/s);F(M7[d]/(s*2.65));
    F((ret(c,d,1)-M1[d])/s);F((ret(c,d,7)-M7[d])/(s*2.65));F((ret(c,d,30)-M30[d])/(s*5.48));
    F((FG[d]-50)/50);F(d>0?(FG[d]-FG[d-1])/10:NAN);F(d>6?(FG[d]-FG[d-7])/20:NAN);
    double f1=FU[c][d],f7=mean(FU[c],d,7),f30=mean(FU[c],d,30);F(f1);F(f7);F(f1-f30);
    int dow=(d+BASE+4)%7;F(sin(2*M_PI*dow/7));F(cos(2*M_PI*dow/7));
    #undef F
    if(k!=K){printf("feature count %d\n",k);exit(1);}
    for(int i=0;i<K;i++){if(isinf(r->x[i]))r->x[i]=NAN;if(r->x[i]>8)r->x[i]=8;if(r->x[i]<-8)r->x[i]=-8;}
  }
}
/* ---------- models ---------- */
static uint32_t rng(uint32_t*s){*s^=*s<<13;*s^=*s>>17;*s^=*s<<5;return *s;}
static double sg(double z){return 1/(1+exp(-z));}
static void logit_fit(const float*X,const uint8_t*y,int n,double*w){     /* Newton + ridge, w[K]=bias */
  memset(w,0,sizeof(double)*(K+1));double lam=0.01*n;
  for(int it=0;it<8;it++){
    static _Thread_local double A[K+1][K+2];memset(A,0,sizeof A);
    for(int i=0;i<n;i++){const float*x=X+(size_t)i*K;double z=w[K];for(int j=0;j<K;j++)z+=w[j]*x[j];double p=sg(z),g=y[i]-p,q=p*(1-p);
      for(int a=0;a<=K;a++){double xa=a<K?x[a]:1;A[a][K+1]+=g*xa;double qa=q*xa;for(int b=a;b<=K;b++)A[a][b]+=qa*(b<K?x[b]:1);}}
    for(int a=0;a<K;a++){A[a][a]+=lam;A[a][K+1]-=lam*w[a];}A[K][K]+=1e-6;
    for(int a=0;a<=K;a++)for(int b=0;b<a;b++)A[a][b]=A[b][a];
    for(int a=0;a<=K;a++){double pv=A[a][a];for(int b=a;b<=K+1;b++)A[a][b]/=pv;for(int r=0;r<=K;r++)if(r!=a){double m=A[r][a];if(m!=0)for(int b=a;b<=K+1;b++)A[r][b]-=m*A[a][b];}}
    double ch=0;for(int a=0;a<=K;a++){w[a]+=A[a][K+1];ch+=fabs(A[a][K+1]);}if(ch<1e-6)break;
  }
}
#define DEPTH 4
#define NT 150
typedef struct{int f[15];uint8_t t[15];double v[16];}Tree;
static void gb_fit(const uint8_t*B,const uint8_t*y,const int*day,int n,Tree*T,double*b0,uint32_t seed){
  double*z=malloc(n*sizeof*z);float*g=malloc(n*4),*q=malloc(n*4);uint8_t*nd=malloc(n),*in=malloc(n);
  double pos=0;for(int i=0;i<n;i++)pos+=y[i];double p0=pos/n;*b0=log(p0/(1-p0));for(int i=0;i<n;i++)z[i]=*b0;
  static _Thread_local double HG[16][K][NB],HH[16][K][NB];static _Thread_local int HN[16][K][NB];
  static _Thread_local uint8_t dayin[MAXD];
  for(int t=0;t<NT;t++){
    for(int d=0;d<MAXD;d++)dayin[d]=(rng(&seed)%100)<70;            /* sample whole days, not rows */
    for(int i=0;i<n;i++){double p=sg(z[i]);g[i]=(float)(p-y[i]);q[i]=(float)(p*(1-p));nd[i]=0;in[i]=dayin[day[i]];}
    uint8_t use[K];for(int j=0;j<K;j++)use[j]=(rng(&seed)%100)<50;
    Tree*tr=&T[t];for(int i=0;i<15;i++){tr->f[i]=0;tr->t[i]=255;}
    for(int lv=0,off=0;lv<DEPTH;off+=1<<lv,lv++){int nn=1<<lv;
      memset(HG,0,sizeof(double)*nn*K*NB);memset(HH,0,sizeof(double)*nn*K*NB);memset(HN,0,sizeof(int)*nn*K*NB);
      for(int i=0;i<n;i++)if(in[i]){const uint8_t*b=B+(size_t)i*K;int a=nd[i];for(int j=0;j<K;j++)if(use[j]){HG[a][j][b[j]]+=g[i];HH[a][j][b[j]]+=q[i];HN[a][j][b[j]]++;}}
      for(int a=0;a<nn;a++){double best=1e-3;int bf=-1,bt=0;
        for(int j=0;j<K;j++)if(use[j]){double G=0,Hs=0;int N=0;for(int b=0;b<NB;b++){G+=HG[a][j][b];Hs+=HH[a][j][b];N+=HN[a][j][b];}
          double gl=0,hl=0;int nl=0;for(int b=0;b<NB-1;b++){gl+=HG[a][j][b];hl+=HH[a][j][b];nl+=HN[a][j][b];if(nl<300||N-nl<300)continue;
            double gr=G-gl,hr=Hs-hl,gain=gl*gl/(hl+20)+gr*gr/(hr+20)-G*G/(Hs+20);if(gain>best){best=gain;bf=j;bt=b;}}}
        if(bf>=0){tr->f[off+a]=bf;tr->t[off+a]=(uint8_t)bt;}}
      for(int i=0;i<n;i++){int a=nd[i];nd[i]=(uint8_t)(2*a+(B[(size_t)i*K+tr->f[off+a]]>tr->t[off+a]));}
    }
    double G[16]={0},Hh[16]={0};for(int i=0;i<n;i++)if(in[i]){G[nd[i]]+=g[i];Hh[nd[i]]+=q[i];}
    for(int a=0;a<16;a++)tr->v[a]=-0.04*G[a]/(Hh[a]+20);
    for(int i=0;i<n;i++)z[i]+=tr->v[nd[i]];
  }
  free(z);free(g);free(q);free(nd);free(in);
}
static double gb_pred(const uint8_t*b,const Tree*T,double b0){double z=b0;for(int t=0;t<NT;t++){int a=0;for(int lv=0,off=0;lv<DEPTH;off+=1<<lv,lv++)a=2*a+(b[T[t].f[off+a]]>T[t].t[off+a]);z+=T[t].v[a];}return z;}
static int cmpf(const void*a,const void*b){float x=*(float*)a,y=*(float*)b;return (x>y)-(x<y);}
static int cmpd(const void*a,const void*b){double x=*(double*)a,y=*(double*)b;return (x>y)-(x<y);}

typedef struct{int c,d,blk;uint8_t y;double zl,zg,fr;double base;}Pred;
static int cmpz(const void*a,const void*b){double x=((Pred*)a)->base,y=((Pred*)b)->base;return (x>y)-(x<y);}

/* accuracy + 95% CI, resampling calendar blocks because coins and overlapping days are not independent */
static void acc_ci(const Pred*P,const int8_t*ok,int n,int len,double*a,double*lo,double*hi,int*cnt){
  static double s[200],m[200];memset(s,0,sizeof s);memset(m,0,sizeof m);int G=0;double S=0,N=0;
  for(int i=0;i<n;i++)if(ok[i]>=0){int g=P[i].d/len;if(g+1>G)G=g+1;s[g]+=ok[i];m[g]++;S+=ok[i];N++;}
  int id[200],u=0;for(int g=0;g<G;g++)if(m[g]>0)id[u++]=g;
  *a=N?S/N:NAN;*cnt=(int)N;if(u<3){*lo=*hi=NAN;return;}
  static double bs[2000];uint32_t sd=12345;for(int b=0;b<2000;b++){double x=0,w=0;for(int k=0;k<u;k++){int g=id[rng(&sd)%u];x+=s[g];w+=m[g];}bs[b]=x/w;}
  qsort(bs,2000,sizeof(double),cmpd);*lo=bs[50];*hi=bs[1949];
}
static void show(const char*nm,const Pred*P,const int8_t*ok,int n,int len){double a,l,h;int c;acc_ci(P,ok,n,len,&a,&l,&h,&c);printf("  %-46s %5.1f%%   [%4.1f - %4.1f]  n=%d\n",nm,100*a,100*l,100*h,c);}

static void direction(int h,int rel){
  int b0=18262-BASE,step=60,nb=(ND-1-h-b0)/step+1;               /* test period starts 2020-01-01 */
  /* labels */
  static double med[MAXD];
  for(int d=0;d+h<ND;d++){double v[NC];int k=0;for(int c=0;c<NC;c++)if(d>=first[c]+60)v[k++]=log(C[c][d+h]/C[c][d]);if(k>=4){qsort(v,k,sizeof(double),cmpd);med[d]=k%2?v[k/2]:(v[k/2-1]+v[k/2])/2;}else med[d]=NAN;}
  Pred*P=malloc(sizeof(Pred)*NR);int np=0;
  int*pos=malloc(sizeof(int)*(nb+1));
  for(int b=0;b<nb;b++){pos[b]=np;for(int i=0;i<NR;i++){int d=R[i].d;if(d>=b0+b*step&&d<b0+(b+1)*step&&d+h<ND){double f=log(C[R[i].c][d+h]/C[R[i].c][d]);if(rel){if(isnan(med[d])||f==med[d])continue;f-=med[d];}P[np].c=R[i].c;P[np].d=d;P[np].blk=b;P[np].fr=f;P[np].y=f>0;P[np].base=i;np++;}}}pos[nb]=np;

  for(int b=0;b<nb;b++){
    int st=b0+b*step,n=0;int*ix=malloc(sizeof(int)*NR);
    for(int i=0;i<NR;i++){int d=R[i].d;if(d+h<st){if(rel&&isnan(med[d]))continue;ix[n++]=i;}}      /* purge */
    float*X=malloc(sizeof(float)*K*(size_t)n);uint8_t*B=malloc(K*(size_t)n),*y=malloc(n);int*dy=malloc(sizeof(int)*n);
    double mu[K],sdv[K];float ed[K][NB];
    float*tmp=malloc(sizeof(float)*n);
    for(int j=0;j<K;j++){int m=0;double s=0,s2=0;for(int i=0;i<n;i++){float v=R[ix[i]].x[j];if(!isnan(v)){tmp[m++]=v;s+=v;s2+=v*v;}}mu[j]=m?s/m:0;sdv[j]=m?sqrt(s2/m-mu[j]*mu[j])+1e-9:1;qsort(tmp,m,4,cmpf);for(int q=1;q<NB-1;q++)ed[j][q]=m?tmp[(int)((double)q/(NB-1)*(m-1))]:0;}
    for(int i=0;i<n;i++){Row*r=&R[ix[i]];double f=log(C[r->c][r->d+h]/C[r->c][r->d]);if(rel)f-=med[r->d];y[i]=f>0;dy[i]=r->d;
      for(int j=0;j<K;j++){float v=r->x[j];X[(size_t)i*K+j]=isnan(v)?0:(float)((v-mu[j])/sdv[j]);int bb=0;if(!isnan(v)){bb=1;while(bb<NB-1&&v>ed[j][bb])bb++;}B[(size_t)i*K+j]=(uint8_t)bb;}}
    double w[K+1],g0;Tree*T=malloc(sizeof(Tree)*NT);logit_fit(X,y,n,w);gb_fit(B,y,dy,n,T,&g0,1000003u*(b+1)+h);
    double up=0;for(int i=0;i<n;i++)up+=y[i];
    for(int p=pos[b];p<pos[b+1];p++){Row*r=&R[(int)P[p].base];double z=w[K];uint8_t bb[K];for(int j=0;j<K;j++){float v=r->x[j];if(!isnan(v))z+=w[j]*(v-mu[j])/sdv[j];int q=0;if(!isnan(v)){q=1;while(q<NB-1&&v>ed[j][q])q++;}bb[j]=(uint8_t)q;}P[p].zl=z;P[p].zg=gb_pred(bb,T,g0);P[p].base=up/n;}
    free(ix);free(X);free(B);free(y);free(dy);free(tmp);free(T);
  }
  int len=h>=14?2*h:30;int8_t*ok=malloc(np);double upr=0;for(int i=0;i<np;i++)upr+=P[i].y;
  printf("\n=== %s, %d-day horizon | test 2020-01-01 .. end | share of 'up' = %.1f%%\n",rel?"BEATS THE COIN MEDIAN (relative)":"PRICE UP OR DOWN",h,100*upr/np);
  if(!rel){
    for(int i=0;i<np;i++)ok[i]=P[i].y;show("always say UP",P,ok,np,len);
    for(int i=0;i<np;i++){int c=P[i].c,d=P[i].d;ok[i]=(C[c][d]>C[c][d-6])==P[i].y;}show("app's fallback (recent trend continues)",P,ok,np,len);
    for(int i=0;i<np;i++){double v=FG[P[i].d];ok[i]=isnan(v)||v==50?-1:((v>50)==P[i].y);}show("app's Fear&Greed signal (greed = bullish)",P,ok,np,len);
    for(int i=0;i<np;i++){double v=FG[P[i].d];ok[i]=isnan(v)||(v>25&&v<75)?-1:((v>50)==P[i].y);}show("  ... only when extreme (<=25 or >=75)",P,ok,np,len);
  }
  for(int i=0;i<np;i++)ok[i]=(P[i].zl>0)==P[i].y;show("NEW logistic regression",P,ok,np,len);
  for(int i=0;i<np;i++)ok[i]=(P[i].zg>0)==P[i].y;show("NEW gradient boosting",P,ok,np,len);
  for(int i=0;i<np;i++)ok[i]=(P[i].zl+P[i].zg>0)==P[i].y;show("NEW average of both",P,ok,np,len);
  /* selective: act only when |p-0.5| is above the q-quantile of EARLIER test blocks */
  double qs[3]={0.5,0.8,0.9};const char*qn[3]={"  ... most confident ~50% of days","  ... most confident ~20%","  ... most confident ~10%"};
  for(int q=0;q<3;q++){double*a=malloc(sizeof(double)*np);for(int b=0;b<nb;b++){int m=pos[b];if(b<4){for(int p=pos[b];p<pos[b+1];p++)ok[p]=-1;continue;}for(int p=0;p<m;p++)a[p]=fabs(P[p].zl+P[p].zg);qsort(a,m,sizeof(double),cmpd);double th=a[(int)(qs[q]*(m-1))];for(int p=pos[b];p<pos[b+1];p++){double z=P[p].zl+P[p].zg;ok[p]=fabs(z)>=th?((z>0)==P[p].y):-1;}}show(qn[q],P,ok,np,len);free(a);}
  /* Brier skill + AUC for the average */
  double br=0,b1=0;for(int i=0;i<np;i++){double p=sg((P[i].zl+P[i].zg)/2);br+=(p-P[i].y)*(p-P[i].y);b1+=(P[i].base-P[i].y)*(P[i].base-P[i].y);}
  Pred*Q=malloc(sizeof(Pred)*np);memcpy(Q,P,sizeof(Pred)*np);for(int i=0;i<np;i++)Q[i].base=Q[i].zl+Q[i].zg;qsort(Q,np,sizeof(Pred),cmpz);double rs=0,pn=0;for(int i=0;i<np;i++)if(Q[i].y){rs+=i+1;pn++;}double auc=(rs-pn*(pn+1)/2)/(pn*(np-pn));
  printf("  AUC %.3f (0.5 = coin flip) | Brier skill vs base rate %+.2f%%\n",auc,100*(1-br/b1));
  free(P);free(Q);free(ok);free(pos);fflush(stdout);
}

/* ---------- range / volatility ---------- */
#define Q 7
static void range(int h){
  int b0=18262-BASE,step=60,nb=(ND-1-h-b0)/step+1;typedef struct{int c,d;double x[Q],y,r;}V;V*v=malloc(sizeof(V)*NR);int n=0;
  for(int i=0;i<NR;i++){int c=R[i].c,d=R[i].d;if(d+h>=ND||d<first[c]+91)continue;V*q=&v[n++];q->c=c;q->d=d;q->x[0]=1;q->x[1]=log(GK[c][d]);q->x[2]=log(mean(GK[c],d,7));q->x[3]=log(mean(GK[c],d,30));q->x[4]=log(mean(GK[c],d,90));q->x[5]=log(mean(GK[0],d,7));q->x[6]=log(mean(GK[0],d,30));double s=0;for(int k=1;k<=h;k++)s+=GK[c][d+k];q->y=log(s/h);q->r=log(C[c][d+h]/C[c][d]);}
  double sse=0,sst=0,cov=0,covS=0,covT=0,pl=0,plS=0,plT=0,wd=0,wdS=0;int m=0;double yc[8]={0},yn[8]={0},ycS[8]={0};
  for(int b=0;b<nb;b++){int st=b0+b*step;double A[Q][Q+1];memset(A,0,sizeof A);double cm[NC]={0};int cn[NC]={0};
    for(int i=0;i<n;i++)if(v[i].d+h<st){for(int a=0;a<Q;a++){for(int e=0;e<Q;e++)A[a][e]+=v[i].x[a]*v[i].x[e];A[a][Q]+=v[i].x[a]*v[i].y;}cm[v[i].c]+=v[i].y;cn[v[i].c]++;}
    for(int a=0;a<Q;a++)A[a][a]+=1e-3;for(int a=0;a<Q;a++){double p=A[a][a];for(int e=a;e<=Q;e++)A[a][e]/=p;for(int r=0;r<Q;r++)if(r!=a){double f=A[r][a];for(int e=a;e<=Q;e++)A[r][e]-=f*A[a][e];}}
    static double z[60000],s1[NC][4000],t1[NC][4000];int nz=0,ns[NC]={0},nt[NC]={0};
    #define PR(q) ({double p_=0;for(int a_=0;a_<Q;a_++)p_+=A[a_][Q]*(q).x[a_];p_;})
    for(int i=0;i<n;i++)if(v[i].d+h<st){if(v[i].d+h>=st-730)z[nz++]=v[i].r/sqrt(h*exp(PR(v[i])));s1[v[i].c][ns[v[i].c]++]=v[i].r;if(v[i].d+h>=st-90)t1[v[i].c][nt[v[i].c]++]=v[i].r;}
    qsort(z,nz,8,cmpd);double ql=z[(int)(.1*(nz-1))],qh=z[(int)(.9*(nz-1))];
    for(int c=0;c<NC;c++){if(ns[c])qsort(s1[c],ns[c],8,cmpd);if(nt[c])qsort(t1[c],nt[c],8,cmpd);}
    for(int i=0;i<n;i++)if(v[i].d>=st&&v[i].d<st+step){int c=v[i].c;if(ns[c]<200||nt[c]<30)continue;double ph=PR(v[i]),sg_=sqrt(h*exp(ph));double lo=ql*sg_,hi=qh*sg_,r=v[i].r;double lS=s1[c][(int)(.1*(ns[c]-1))],hS=s1[c][(int)(.9*(ns[c]-1))];double lT=t1[c][(int)(.1*(nt[c]-1))],hT=t1[c][(int)(.9*(nt[c]-1))];
      #define PB(l_,h_) ((r<(l_)?((l_)-r)*.9:(r-(l_))*.1)+(r>(h_)?(r-(h_))*.9:((h_)-r)*.1))
      sse+=(v[i].y-ph)*(v[i].y-ph);double cm_=cm[c]/cn[c];sst+=(v[i].y-cm_)*(v[i].y-cm_);int in=r>=lo&&r<=hi,iS=r>=lS&&r<=hS,iT=r>=lT&&r<=hT;cov+=in;covS+=iS;covT+=iT;pl+=PB(lo,hi);plS+=PB(lS,hS);plT+=PB(lT,hT);wd+=hi-lo;wdS+=hS-lS;m++;
      int ep=v[i].d+BASE,yr=(int)((ep-18262)/365.25);if(yr>7)yr=7;yc[yr]+=in;ycS[yr]+=iS;yn[yr]++;}
  }
  double mn=1,mx=0,mnS=1,mxS=0;for(int y=0;y<8;y++)if(yn[y]>500){double a=yc[y]/yn[y],e=ycS[y]/yn[y];if(a<mn)mn=a;if(a>mx)mx=a;if(e<mnS)mnS=e;if(e>mxS)mxS=e;}
  printf("  %2dd | volatility forecast R2 %.2f | 80%% cone actually held: NEW %.1f%% (worst/best year %.0f-%.0f%%)  fixed-history %.1f%% (%.0f-%.0f%%)  last-90d %.1f%% | error vs fixed %+.1f%%, vs last-90d %+.1f%%\n",h,1-sse/sst,100*cov/m,100*mn,100*mx,100*covS/m,100*mnS,100*mxS,100*covT/m,100*(pl/plS-1),100*(pl/plT-1));
  free(v);
}
int main(int ac,char**av){
  load();build();
  if(ac<3){printf("coins=%d rows=%d days=%d features=%d\n",NC,NR,ND,K);return 0;}
  int h=atoi(av[2]);
  if(av[1][0]=='a')direction(h,0);else if(av[1][0]=='r')direction(h,1);else range(h);
  return 0;
}
