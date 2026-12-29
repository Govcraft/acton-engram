import sys; from texts import a,W
import model2vec,numpy as np
class Stop(Exception): pass
o=a.Replay.write
def w(self,path,v,r=None):
    o(self,path,v,r); raise Stop
a.Replay.write=w
class M:
    def encode(s,t): return np.ones((len(t),2))
model2vec.StaticModel.from_pretrained=staticmethod(lambda p:M())
try: a.wildchat(W)
except Stop: print('ok')
