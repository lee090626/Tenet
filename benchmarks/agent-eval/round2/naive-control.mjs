const chk=(lo,hi,x)=>{ if(!Number.isInteger(x)||x<lo||x>hi) throw new RangeError("bad"); };
export function deposit_interest(p,r,d){chk(0,1e12,p);chk(0,2000,r);chk(0,366,d);return Math.floor(p*r*d/(10000*365));}
export function contract_total(u,q){chk(0,1e12,u);chk(0,1000,q);return Math.floor((u*q*97+50)/100);}
